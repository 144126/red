import { describe, it, expect, vi, beforeEach, afterEach } from 'vitest';
import { embed, embed_many, quick } from '../or';
import { DIM, ZV } from '../qdrant';

const ENV = { QDRANT_URL: 'u', QDRANT_KEY: 'k', OPENROUTER: 'key' };
const ok = (body: unknown) => Promise.resolve(new Response(JSON.stringify(body), { status: 200 }));
const fetchMock = vi.fn();

beforeEach(() => {
	fetchMock.mockReset();
	vi.stubGlobal('fetch', fetchMock);
	vi.spyOn(console, 'error').mockImplementation(() => {});
});
afterEach(() => vi.unstubAllGlobals());

const sent = () => JSON.parse(fetchMock.mock.calls[0][1].body);

describe('embed_many', () => {
	const run = vi.fn();
	const env = { ...ENV, AI: { run } };
	const row = (...x: number[]) => [...x, ...new Array(1024 - x.length).fill(0)];
	beforeEach(() => run.mockReset());

	it('returns vectors in order, length 1, padded to the size of the collection', async () => {
		run.mockResolvedValue({ data: [row(3, 4), row(0, 2)] });
		const out = await embed_many(env, ['about me', 'a post']);
		expect(run).toHaveBeenCalledWith('@cf/baai/bge-m3', { text: ['about me', 'a post'] });
		expect(out[0].length).toBe(DIM);
		expect(out[0][0]).toBeCloseTo(0.6);
		expect(out[0][1]).toBeCloseTo(0.8);
		expect(out[1][1]).toBeCloseTo(1);
	});

	it('skips blank texts without asking the model about them', async () => {
		run.mockResolvedValue({ data: [row(3)] });
		const out = await embed_many(env, ['  ', 'real']);
		expect(run).toHaveBeenCalledWith('@cf/baai/bge-m3', { text: ['real'] });
		expect(out[0]).toBe(ZV);
		expect(out[1][0]).toBeCloseTo(1);
	});

	it('returns zero vectors when the model is down, never throws', async () => {
		const down = { ...ENV, AI: { run: () => Promise.reject(new Error('down')) } };
		expect(await embed_many(down, ['a', 'b'])).toEqual([ZV, ZV]);
	});

	it('rejects a vector of the wrong size', async () => {
		run.mockResolvedValue({ data: [[0.1, 0.2]] });
		expect(await embed(env, 'x')).toBe(ZV);
	});

	it('returns a zero vector where there is no model', async () => {
		expect(await embed(ENV, 'x')).toBe(ZV);
	});
});

describe('quick', () => {
	it('asks lfm and returns only the answer text', async () => {
		fetchMock.mockReturnValue(
			ok({ choices: [{ message: { content: ' you both love boats ', reasoning: 'hmm' } }] })
		);
		expect(await quick(ENV, 'sys', 'user')).toBe('you both love boats');
		expect(sent().model).toBe('liquid/lfm-2.5-2.6b:free');
		expect(sent().messages).toEqual([
			{ role: 'system', content: 'sys' },
			{ role: 'user', content: 'user' }
		]);
	});

	it('returns empty on any failure', async () => {
		fetchMock.mockReturnValue(Promise.resolve(new Response('', { status: 503 })));
		expect(await quick(ENV, 'sys', 'user')).toBe('');
		fetchMock.mockReturnValue(Promise.reject(new Error('net')));
		expect(await quick(ENV, 'sys', 'user')).toBe('');
	});
});

describe('free-tier slice', () => {
	const lim = (success: boolean) => ({ limit: vi.fn().mockResolvedValue({ success }) });

	it('a spent quick slice skips the model', async () => {
		expect(await quick({ ...ENV, RL_OR_QUICK: lim(false) }, 'sys', 'user')).toBe('');
		expect(fetchMock).not.toHaveBeenCalled();
	});
});
