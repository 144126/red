import type { PageServerLoad } from './$types';
import { error } from '@sveltejs/kit';
import { env } from '$env/dynamic/private';
import { ensure } from '$lib/server/qdrant';
import { uid_by_username } from '$lib/server/username';
import { get_user } from '$lib/server/user';
import { alike } from '$lib/server/people';
import { ADULT, both, is_ready } from '$lib/alike';

/** "how alike are we?" — the link one person sends another */
export const load: PageServerLoad = async ({ params, locals, url }) => {
	await ensure(env);
	const id = await uid_by_username(env, params.username);
	const [them, me] = await Promise.all([
		id ? get_user(env, id) : null,
		locals.user ? get_user(env, locals.user.id) : null
	]);
	if (!id || !them || (them.ag ?? ADULT) < ADULT) throw error(404, 'not found');
	const mine = locals.user?.id === id;
	const ready = is_ready(me);
	return {
		o: url.origin,
		them: { id, u: them.u, p: them.p, i: them.i ?? [] },
		me: me ? { u: me.u, p: me.p, i: me.i ?? [], ag: me.ag } : null,
		mine,
		ready,
		both: both(me?.i, them.i),
		m: ready && !mine && locals.user ? await alike(env, locals.user.id, id).catch(() => null) : null
	};
};
