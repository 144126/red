import { json, error } from '@sveltejs/kit';
import type { RequestHandler } from './$types';
import { env } from '$env/dynamic/private';
import { put_face } from '$lib/server/face';
import { guard } from '$lib/server/rl';

/** body: the picture itself, already cropped square and shrunk by the browser */
export const POST: RequestHandler = async ({ request, locals, platform }) => {
	if (!locals.user) throw error(401, 'auth');
	await guard(platform, 'RL_UPLOAD', locals.user.id);
	const url = await put_face(env, locals.user.id, await request.arrayBuffer());
	if (!url) throw error(415, 'that is not a photo, or it is too big');
	return json({ p: url });
};
