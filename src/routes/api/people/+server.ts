import { json, error } from '@sveltejs/kit';
import type { RequestHandler } from './$types';
import { env } from '$env/dynamic/private';
import { ensure } from '$lib/server/qdrant';
import { people } from '$lib/server/people';
import { guard } from '$lib/server/rl';

/** the faces most like you, or most like what you searched for */
export const GET: RequestHandler = async ({ url, locals, platform }) => {
	if (!locals.user) throw error(401, 'auth');
	await guard(platform, 'RL_SEARCH', locals.user.id);
	await ensure(env);
	const g = (k: string) => url.searchParams.get(k)?.trim() || undefined;
	const r = await people(env, locals.x2_ws, locals.user.id, {
		q: g('q'),
		gender: g('gender'),
		country: g('country'),
		state: g('state'),
		age_min: Number(g('age_min')) || undefined,
		age_max: Number(g('age_max')) || undefined,
		online: g('online') === '1'
	});
	if (!r) throw error(409, 'not_ready');
	return json({ r });
};
