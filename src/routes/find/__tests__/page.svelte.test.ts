// @vitest-environment jsdom
import { describe, it, expect, vi, beforeEach } from 'vitest';
import { render, screen, fireEvent } from '@testing-library/svelte';
import { writable } from 'svelte/store';

vi.mock('$app/stores', () => ({ page: writable({ url: new URL('https://x/find') }) }));
vi.mock('$app/navigation', () => ({
	goto: vi.fn(),
	invalidateAll: vi.fn().mockResolvedValue(undefined)
}));
vi.mock('$lib/LocationPicker.svelte', () => ({ default: () => {} }));
vi.mock('$lib/components/Select.svelte', () => ({ default: () => {} }));

import Page from '../+page.svelte';

const calls = () => vi.mocked(globalThis.fetch).mock.calls;
const visitor = { o: 'https://x', ready: false, me: null, interests: [], about: '', gender: '' };
const me = { id: 'me', u: 'ed', i: ['anime', 'football', 'jazz'], guest: false };

beforeEach(() => {
	globalThis.fetch = vi.fn().mockImplementation(async () =>
		Response.json({
			r: [
				{ id: 'b', u: 'secret_name', i: ['anime', 'chess', 'boats'], b: ['anime'], m: 88, o: true }
			]
		})
	);
});

describe('the front door', () => {
	it('asks for three words and an age before it shows anyone', async () => {
		render(Page, { props: { data: visitor } } as never);
		expect(screen.getByRole('button', { name: /3 more to go/ })).toBeDisabled();
		const box = screen.getByLabelText('a word about you');
		await fireEvent.input(box, { target: { value: 'anime, jazz, chess,' } });
		await fireEvent.click(screen.getByRole('button', { name: /show me my people/ }));
		expect(calls()).toHaveLength(0);
		await fireEvent.input(screen.getByLabelText('your age'), { target: { value: '20' } });
		await fireEvent.click(screen.getByRole('button', { name: /show me my people/ }));
		expect(calls()[0][0]).toBe('/api/profile');
		expect(JSON.parse(String(calls()[0][1]?.body))).toMatchObject({
			interests: ['anime', 'jazz', 'chess'],
			age: 20
		});
	});

	it('turns away someone under 18', async () => {
		globalThis.fetch = vi.fn().mockResolvedValue(Response.json({ message: 'minor' }, { status: 403 }));
		render(Page, {
			props: { data: { ...visitor, interests: ['anime', 'jazz', 'chess'] } }
		} as never);
		await fireEvent.input(screen.getByLabelText('your age'), { target: { value: '15' } });
		await fireEvent.click(screen.getByRole('button', { name: /show me my people/ }));
		expect(await screen.findByText('red is for adults.')).toBeInTheDocument();
	});
});

describe('the people', () => {
	it('shows how alike each person is, and nobody’s name', async () => {
		render(Page, { props: { data: { ...visitor, ready: true, me, interests: me.i } } } as never);
		expect(await screen.findByText(/88/)).toBeInTheDocument();
		expect(screen.queryByText(/secret_name/)).toBeNull();
	});
});
