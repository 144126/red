import { json, error } from '@sveltejs/kit';
import type { RequestHandler } from './$types';
import { env } from '$env/dynamic/private';
import { get_user } from '$lib/server/user';
import { set_payload } from '$lib/server/qdrant';

/** hide one person: neither sees or can message the other. `{ clear: true }` undoes them all */
export const POST: RequestHandler = async ({ request, locals }) => {
	if (!locals.user) throw error(401, 'auth');
	const b = (await request.json().catch(() => null)) as { id?: unknown; clear?: unknown } | null;
	const me = await get_user(env, locals.user.id, true);
	if (!me) throw error(404, 'no user');
	if (b?.clear === true) {
		await set_payload(env, locals.user.id, { nx: [] });
		return json({ ok: true });
	}
	if (typeof b?.id !== 'string' || !/^[0-9a-f-]{36}$/i.test(b.id) || b.id === locals.user.id)
		throw error(400, 'who?');
	const rest = (me.nx ?? []).filter((x) => x !== b.id);
	await set_payload(env, locals.user.id, { nx: [b.id, ...rest].slice(0, 500) });
	return json({ ok: true });
};
