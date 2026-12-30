import { ids, eq, range, scroll, search, get_secret, retrieve_one, V, type Cond } from './qdrant';
import { embed, type AiEnv } from './or';
import { fresh_vector } from './vectors';
import { get_user } from './user';
import { ADULT, both, is_ready, percent } from '../alike';
import type { User } from '../types';

/** one face in the grid. No name on purpose: people are met here, not looked up */
export type Person = {
	id: string;
	p?: string; // picture
	m?: number; // percent alike, absent while there is no vector to compare
	i: string[]; // their words
	b: string[]; // the ones you share
	a?: string;
	ag?: number;
	pl?: string; // place
	o?: true; // online
};

export type Wants = {
	q?: string;
	gender?: string;
	country?: string;
	state?: string;
	age_min?: number;
	age_max?: number;
	online?: boolean;
};

const MAX = 60;

const country_name = (co?: string): string | undefined => {
	try {
		return co ? new Intl.DisplayNames(['en'], { type: 'region' }).of(co)?.toLowerCase() : undefined;
	} catch {
		return undefined;
	}
};

/** who of these is here right now; null when the live worker cannot say */
export async function presence(
	env: AiEnv,
	ws: Fetcher,
	uids: string[]
): Promise<Set<string> | null> {
	if (!uids.length) return new Set();
	try {
		const res = await ws.fetch('https://x2-ws/online', {
			method: 'POST',
			headers: {
				'content-type': 'application/json',
				authorization: `Bearer ${await get_secret(env.SECRET, env.DEV_SECRET)}`
			},
			body: JSON.stringify({ uids })
		});
		const data = res.ok ? ((await res.json()) as { online?: unknown }) : null;
		return Array.isArray(data?.online) ? new Set(data.online as string[]) : null;
	} catch {
		return null;
	}
}

/** adults who said enough about themselves, minus me and anyone either of us hid */
const matchable = (uid: string, me: User, extra: Cond[] = []) => ({
	must: [eq('s', 'u'), range('ag', ADULT), range('jn', 1), ...extra],
	must_not: [ids([uid, ...(me.nx ?? [])])]
});

export async function people(env: AiEnv, ws: Fetcher, uid: string, w: Wants = {}) {
	const me = await get_user(env, uid);
	if (!me || !is_ready(me)) return null;
	const where: Cond[] = [
		...(w.gender ? [eq('r', w.gender)] : []),
		...(w.country ? [eq('co', w.country)] : []),
		...(w.state ? [eq('st', w.state)] : []),
		...(w.age_min || w.age_max ? [range('ag', w.age_min, w.age_max)] : [])
	];
	const q = w.q?.trim().slice(0, 200);
	const vec = q ? await embed(env, q) : await fresh_vector(env, uid);
	const cond = matchable(uid, me, where);
	const hits = vec?.some((x) => x !== 0)
		? await search(env, vec, cond, MAX)
		: await scroll(env, cond, MAX);
	const rows = hits
		.map((h) => ({ id: String(h.id), u: h.payload as unknown as User, score: h.score }))
		.filter(({ u }) => is_ready(u) && !u.nx?.includes(uid));
	const live = await presence(
		env,
		ws,
		rows.map((r) => r.id)
	);
	const out = rows.map(({ id, u, score }): Person => ({
		id,
		p: u.p,
		m: score === undefined ? undefined : percent(score),
		i: u.i ?? [],
		b: both(u.i, me.i),
		a: u.a || undefined,
		ag: u.ag,
		pl: u.ci?.trim().toLowerCase() || country_name(u.co),
		...(live?.has(id) ? { o: true as const } : {})
	}));
	return w.online && live ? out.filter((x) => x.o) : out;
}

/** two people's percent, embedding either one now if their words just changed */
export async function alike(env: AiEnv, a: string, b: string): Promise<number | null> {
	const [x, y] = await Promise.all([fresh_vector(env, a), fresh_vector(env, b)]);
	if (!x || !y || x.length !== y.length) return null;
	let dot = 0;
	let nx = 0;
	let ny = 0;
	for (let i = 0; i < x.length; i++) {
		dot += x[i] * y[i];
		nx += x[i] * x[i];
		ny += y[i] * y[i];
	}
	return nx && ny ? percent(dot / Math.sqrt(nx * ny)) : null;
}

/** new faces since `from` that suit this person: how many, and the closest one's percent */
export async function newcomers(
	env: AiEnv,
	uid: string,
	me: User,
	from: number,
	least = 55
): Promise<{ n: number; top: number }> {
	const v = (await retrieve_one(env, uid, true))?.vector as Record<string, number[]> | undefined;
	const vec = v?.[V];
	if (!vec?.some((x) => x !== 0)) return { n: 0, top: 0 };
	const hits = await search(env, vec, matchable(uid, me, [range('jn', from + 1)]), MAX);
	const fit = hits
		.filter((h) => {
			const u = h.payload as unknown as User;
			return is_ready(u) && !u.nx?.includes(uid);
		})
		.map((h) => percent(h.score ?? 0))
		.filter((m) => m >= least);
	return { n: fit.length, top: Math.max(0, ...fit) };
}
