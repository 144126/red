import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';

const archived = vi.hoisted(() => [] as { s: string; id: string; lk?: string }[]);
vi.mock('../../../src/lib/server/chat', () => ({
	archive_tod_msg: vi.fn(async (_env, record) => void archived.push(record))
}));
vi.mock('../../../src/lib/server/user', () => ({ get_user: vi.fn(async () => ({ s: 'u' })) }));
vi.mock('../../../src/lib/server/msg_crypto', () => ({
	encrypt_text: vi.fn(async () => 'sealed')
}));

import { fetch_tod, flush_tod, tick_due_tod } from '../tod_store';
import { tod_step_ms } from '../../../src/lib/tod';

const a = '00000000-0000-4000-8000-00000000000a';
const b = '00000000-0000-4000-8000-00000000000b';

/** the parts of durable object storage the game uses */
function storage() {
	const m = new Map<string, unknown>();
	const s = {
		get: async (k: string | string[]) =>
			Array.isArray(k)
				? new Map(k.filter((x) => m.has(x)).map((x) => [x, structuredClone(m.get(x))]))
				: structuredClone(m.get(k)),
		put: async (k: string | Record<string, unknown>, v?: unknown) => {
			for (const [key, value] of typeof k === 'string' ? [[k, v] as const] : Object.entries(k))
				m.set(key, structuredClone(value));
		},
		delete: async (k: string | string[]) => [k].flat().forEach((x) => m.delete(x)),
		list: async ({ prefix = '', limit = 1000 }) =>
			new Map(
				[...m]
					.filter(([k]) => k.startsWith(prefix))
					.sort(([x], [y]) => x.localeCompare(y))
					.slice(0, limit)
			),
		transaction: async <T>(run: (store: unknown) => Promise<T>) => run(s),
		setAlarm: async () => {},
		deleteAlarm: async () => {},
		getAlarm: async () => null
	};
	return s as unknown as DurableObjectStorage;
}

const env = {
	SECRET: 'shh',
	CHAT_HUB: { idFromName: (n: string) => n, get: () => ({ fetch: async () => new Response() }) }
} as never;

async function call(store: DurableObjectStorage, actor: string, command?: Record<string, unknown>) {
	const res = await fetch_tod(
		store,
		env,
		new Request(`https://x/tod/${a}|${b}`, {
			method: command ? 'POST' : 'GET',
			headers: { 'content-type': 'application/json', 'x-tod-user': actor },
			...(command && { body: JSON.stringify({ j: crypto.randomUUID(), ...command }) })
		})
	);
	await flush_tod(store, env);
	return (await res.json()) as { g: { i: string; v: number; s: string }; e: string | null };
}

async function start(store: DurableObjectStorage) {
	const invite = await call(store, a, { k: 'i', i: null, v: 0 });
	return (await call(store, b, { k: 'j', i: invite.g.i, v: invite.g.v, c: 'b' })).g;
}

const cards = () => archived.filter((r) => r.s === 'm');
const releases = () => archived.filter((r) => r.s === 'lr');

beforeEach(() => {
	archived.length = 0;
	vi.useFakeTimers({ toFake: ['Date'] });
});
afterEach(() => vi.useRealTimers());

describe('game cards are held until the game is over', () => {
	it('holds them through timeouts and the forfeit, then releases once', async () => {
		const store = storage();
		let game = await start(store);
		const seen = new Set<string>([game.s]);
		for (let step = 0; step < 200 && game.s !== 'f'; step++) {
			// one step at a time, so the forfeit is seen between playing and finished
			vi.setSystemTime(Date.now() + tod_step_ms + 1000);
			await tick_due_tod(store);
			await flush_tod(store, env);
			game = (await call(store, a)).g;
			seen.add(game.s);
			if (game.s !== 'f') expect(releases()).toEqual([]);
		}
		expect(game.s).toBe('f');
		expect(cards().length).toBeGreaterThan(0);
		expect(releases()).toHaveLength(1);
		expect(new Set(cards().map((c) => c.lk))).toEqual(new Set([releases()[0].id]));
		// the release is written after every card of the batch that ended the game
		expect(archived.at(-1)?.s).toBe('lr');
		// a decided game owes a forfeit first, and stays held through it
		expect([...seen]).toEqual(['p', 'o', 'f']);
	});

	it('releases when a player ends the game', async () => {
		const store = storage();
		const game = await start(store);
		const ended = await call(store, a, { k: 'e', i: game.i, v: game.v });
		expect(ended.g.s).toBe('f');
		expect(releases()).toHaveLength(1);
		expect(cards().every((c) => c.lk === releases()[0].id)).toBe(true);
	});
});
