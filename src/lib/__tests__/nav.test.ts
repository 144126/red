import { describe, expect, it } from 'vitest';
import { PLACES, TABS, place_of, up } from '$lib/nav';

describe('nav', () => {
	it('has four tabs, people first', () => {
		expect(TABS.map((t) => t.name)).toEqual(['people', 'talk', 'chats', 'me']);
	});

	it('knows a place from any other page, and people by both addresses', () => {
		for (const [href] of PLACES) expect(place_of(href)).toBe(href);
		expect(place_of('/find')).toBe('/');
		expect(place_of('/chats')).toBeUndefined();
		expect(place_of('/p/x')).toBeUndefined();
	});

	it('sends a page without a tab to the one above it', () => {
		expect(up('/p/x')).toBe('/board');
		expect(up('/blog/x')).toBe('/blog');
		expect(up('/blog')).toBe('/');
		expect(up('/privacy')).toBe('/');
	});
});
