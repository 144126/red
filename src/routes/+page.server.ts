import { redirect } from '@sveltejs/kit';
import { env } from '$env/dynamic/private';
import { front } from '$lib/server/front';
import type { PageServerLoad } from './$types';

export const load: PageServerLoad = async ({ url, locals }) => {
	// notifications sent before the calls moved to their own page
	if (url.searchParams.has('talk')) throw redirect(302, '/talk?talk=1');
	return { o: url.origin, ...(await front(env, locals.user?.id)) };
};
