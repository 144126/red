import { MessageCircle, Radio, UserRound, UsersRound } from '@lucide/svelte';
import type { Component } from 'svelte';

// The same shell as the android app: four tabs, and the places the first one holds. Everything
// else (feedback, blog, privacy, sign out) sits at the foot of /me, or of the page when signed out.
export const PLACES: [href: string, name: string][] = [
	['/', 'people'],
	['/rooms', 'rooms'],
	['/board', 'board'],
	['/services', 'services']
];

export const TABS: { href: string; name: string; icon: Component }[] = [
	{ href: '/', name: 'people', icon: UsersRound },
	{ href: '/talk', name: 'talk', icon: Radio },
	{ href: '/chats', name: 'chats', icon: MessageCircle },
	{ href: '/me', name: 'me', icon: UserRound }
];

/** which of PLACES a path is, if any; /find is the people page's other address */
export const place_of = (path: string) =>
	PLACES.find(([href]) => href === (path === '/find' ? '/' : path))?.[0];

/** the page above one that has no tab of its own */
export function up(path: string): string {
	if (path.startsWith('/p/')) return '/board';
	return path.startsWith('/blog/') ? '/blog' : '/';
}
