import type { QEnv } from './qdrant';
import { get_user, is_device_only } from './user';
import { is_ready } from '../alike';

/** what the front door and the people page both need to know about whoever is here */
export async function front(env: QEnv, uid?: string) {
	const u = uid ? await get_user(env, uid) : null;
	return {
		about: u?.a ?? '',
		interests: u?.i ?? [],
		gender: u?.r ?? '',
		age: u?.ag,
		ready: is_ready(u),
		me: u && uid ? { id: uid, u: u.u, p: u.p, i: u.i ?? [], guest: is_device_only(u) } : null
	};
}
