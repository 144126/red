import type { User } from '../types';
import { ensure, overwrite_payload, type QEnv } from './qdrant';
import { get_user } from './user';
import { stale, user_text } from './vectors';
import { ABOUT_MAX } from '../limits';
import { ADULT, is_ready } from '../alike';
import { normalize_username, validate_username, username_free } from './username';

// save editable profile fields; a changed about or interests is re-embedded by vectors.ts
export async function save_profile(
	env: QEnv,
	uid: string,
	data: {
		username?: string;
		about?: string;
		interests?: string[];
		age?: number;
		gender?: string;
		country?: string;
		state?: string;
		city?: string;
		whatsapp?: string;
		tz?: string;
	}
): Promise<void> {
	await ensure(env);
	const cur = await get_user(env, uid, true);
	if (!cur) throw new Error('no_user');

	let username = cur.u;
	if (data.username !== undefined && data.username.trim() && data.username.trim() !== cur.u) {
		const want = validate_username(normalize_username(data.username));
		if (!want) throw new Error('bad_username');
		if (!(await username_free(env, want, uid))) throw new Error('username_taken');
		username = want;
	}

	// an age under 18 is kept and cannot be edited upwards: the door has to stay shut after the
	// first honest answer, or it is only a hint about which number to type
	if (cur.ag !== undefined && cur.ag < ADULT) throw new Error('minor');
	const age = data.age === undefined ? cur.ag : Math.trunc(data.age);
	if (age !== undefined && !(age >= 1 && age <= 120)) throw new Error('bad_age');

	const merged: User = {
		...cur,
		u: username,
		a: data.about === undefined ? cur.a : data.about.slice(0, ABOUT_MAX),
		i: data.interests ? words(data.interests) : cur.i,
		ag: age,
		tz: data.tz ?? cur.tz,
		r: data.gender ?? cur.r,
		co: data.country ?? cur.co,
		st: data.state ?? cur.st,
		ci: data.city ?? cur.ci,
		w:
			data.whatsapp !== undefined
				? data.whatsapp
					? await cleanWhatsApp(data.whatsapp, data.country ?? cur.co)
					: undefined
				: cur.w
	};

	if (is_ready(merged)) merged.jn ??= Date.now();

	// the sweeper in vectors.ts re-embeds within a minute; the old vector serves until then
	const changed = user_text(merged.a, merged.i) !== user_text(cur.a, cur.i);
	await overwrite_payload(env, uid, {
		...merged,
		...(changed ? stale() : {})
	} as unknown as Record<string, unknown>);
}

/** trimmed, no repeats, sane sizes */
function words(raw: string[]): string[] {
	const seen = new Map<string, string>();
	for (const x of raw) {
		const w = String(x).trim().slice(0, 100);
		if (w) seen.set(w.toLowerCase(), seen.get(w.toLowerCase()) ?? w);
	}
	return [...seen.values()].slice(0, 30);
}

async function cleanWhatsApp(num: string, country?: string): Promise<string | undefined> {
	const s = num.trim();
	if (!s) return undefined;
	const { Country } = await import('country-state-city');
	const phonecode = country ? Country.getCountryByCode(country)?.phonecode : undefined;
	let cleaned = s;
	if (phonecode && cleaned.startsWith(`+${phonecode}`))
		cleaned = cleaned.slice(phonecode.length + 1);
	else if (cleaned.startsWith('0')) cleaned = cleaned.slice(1);
	return cleaned || undefined;
}
