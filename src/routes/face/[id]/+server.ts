import { error } from '@sveltejs/kit';
import type { RequestHandler } from './$types';
import { env } from '$env/dynamic/private';
import { get_face } from '$lib/server/face';

/** a new picture gets a new `?v=`, so a stored one never changes and may be kept forever */
export const GET: RequestHandler = async ({ params, url, platform }) => {
	if (!/^[0-9a-f-]{36}$/i.test(params.id)) throw error(404, 'not found');
	const cache = (platform?.caches as unknown as { default?: Cache } | undefined)?.default;
	const key = new Request(`${url.origin}/face/${params.id}?v=${url.searchParams.get('v') ?? ''}`);
	const hit = await cache?.match(key).catch(() => undefined);
	if (hit) return new Response(hit.body, hit);
	const face = await get_face(env, params.id);
	if (!face) throw error(404, 'not found');
	const res = new Response(face.b as unknown as BodyInit, {
		headers: {
			'content-type': face.y,
			'x-content-type-options': 'nosniff',
			'cache-control': 'public, max-age=31536000, immutable'
		}
	});
	if (cache) platform?.ctx?.waitUntil(cache.put(key, res.clone()));
	return res;
};
