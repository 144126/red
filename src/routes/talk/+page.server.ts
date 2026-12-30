import { env } from '$env/dynamic/private';
import { front } from '$lib/server/front';
import type { PageServerLoad } from './$types';

export const load: PageServerLoad = ({ locals }) => front(env, locals.user?.id);
