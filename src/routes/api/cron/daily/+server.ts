import { json, error } from '@sveltejs/kit';
import type { RequestHandler } from './$types';
import { env } from '$env/dynamic/private';
import { ensure, eq, get_secret, range, scroll, set_payload } from '$lib/server/qdrant';
import { newcomers } from '$lib/server/people';
import { ws_headers } from '$lib/server/ws_auth';
import { ADULT, PING_HOUR } from '$lib/alike';
import type { User } from '$lib/types';

// ponytail: each person costs three database calls and a worker's free plan allows 50 a request,
// so 12 a minute, 720 a day; raise it when red outgrows that
const BATCH = 12;

/**
 * Once a day, all in the same hour so people are around together, tells each person who has
 * joined since their last check and is like them. Nobody new, no ping. The x2-ws cron calls it
 * every minute of that hour; `dp` marks who is done.
 */
export const POST: RequestHandler = async ({ request, locals }) => {
	const expected = await get_secret(env.SECRET);
	if (!expected || request.headers.get('authorization') !== `Bearer ${expected}`)
		throw error(401, 'unauthorized');
	await ensure(env);
	const now = Date.now();
	const today = new Date(now).setUTCHours(PING_HOUR, 0, 0, 0);
	const due = await scroll(
		env,
		{
			must: [eq('s', 'u'), range('ag', ADULT), range('jn', 1)],
			must_not: [range('dp', today)]
		},
		BATCH
	);
	let sent = 0;
	const headers = await ws_headers(env);
	for (const pt of due) {
		const id = String(pt.id);
		const u = pt.payload as unknown as User;
		// marked first: a crash halfway may lose a ping, never repeat one
		await set_payload(env, id, { dp: now });
		const { n, top } = await newcomers(env, id, u, Math.max(u.dp ?? 0, u.jn ?? 0));
		if (!n) continue;
		const r = await locals.x2_ws
			.fetch('https://x2-ws/notice/match', {
				method: 'POST',
				headers,
				body: JSON.stringify({ uid: id, n, top })
			})
			.catch(() => null);
		if (r?.ok) sent++;
	}
	return json({ ok: true, n: due.length, sent });
};
