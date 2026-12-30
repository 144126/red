import { get_secret, DIM, ZV, type QEnv, type SecretVal } from './qdrant';

const OPENROUTER = 'https://openrouter.ai/api/v1';
const EMBED_MODEL = '@cf/baai/bge-m3';
const QUICK_MODEL = 'liquid/lfm-2.5-2.6b:free';

// bge-m3 returns 1024 numbers. Zeros after them change no angle, so the collection keeps its
// size and nothing has to be rebuilt.
const SIZE = 1024;
function fit(v: unknown): number[] | null {
	if (!Array.isArray(v) || v.length !== SIZE) return null;
	const n = Math.hypot(...(v as number[]));
	return n ? [...(v as number[]).map((x) => x / n), ...new Array(DIM - SIZE).fill(0)] : null;
}

type Limiter = { limit(o: { key: string }): Promise<{ success: boolean }> };
export type AiEnv = QEnv & {
	AI?: { run(model: string, input: unknown): Promise<unknown> };
	OPENROUTER?: SecretVal;
	RL_OR_QUICK?: Limiter;
};

// OpenRouter's free tier allows 20 requests a minute for the whole key, shared with
// apexlinks.org, so its one use left here spends a slice. No binding, no cap.
const slice = async (l?: Limiter) => !l || (await l.limit({ key: 'or' })).success;

/**
 * One vector per text, in order, from Cloudflare Workers AI. A text that could not be embedded
 * comes back as ZV, so callers keep their existing "all zeros means no vector" checks.
 */
export async function embed_many(env: AiEnv, texts: string[]): Promise<number[][]> {
	const out = texts.map(() => ZV);
	const todo = texts.map((t, i) => [t.trim().slice(0, 8000), i] as const).filter(([t]) => t);
	if (!env.AI || !todo.length) return out;
	try {
		const r = (await env.AI.run(EMBED_MODEL, { text: todo.map(([t]) => t) })) as {
			data?: unknown[];
		};
		(r.data ?? []).forEach((raw, n) => {
			const v = fit(raw);
			if (v && todo[n]) out[todo[n][1]] = v;
		});
	} catch (e) {
		console.error('[EMBED] failed', e);
	}
	return out;
}

export async function embed(env: AiEnv, text: string): Promise<number[]> {
	return (await embed_many(env, [text]))[0];
}

/**
 * One short completion from the small fast model, or '' when it is down, rate limited or says
 * nothing. Callers treat '' as "skip this nicety", never as an error the user has to see.
 */
export async function quick(
	env: AiEnv,
	system: string,
	user: string,
	max_tokens = 1200
): Promise<string> {
	const key = await get_secret(env.OPENROUTER);
	if (!key || !(await slice(env.RL_OR_QUICK))) return '';
	try {
		const r = await fetch(`${OPENROUTER}/chat/completions`, {
			method: 'POST',
			headers: { Authorization: `Bearer ${key}`, 'Content-Type': 'application/json' },
			// lfm always reasons first, so max_tokens has to leave room for that before the answer
			body: JSON.stringify({
				model: QUICK_MODEL,
				messages: [
					{ role: 'system', content: system },
					{ role: 'user', content: user }
				],
				max_tokens,
				temperature: 0.4
			}),
			signal: AbortSignal.timeout(30_000)
		});
		if (!r.ok) {
			console.error('[QUICK]', r.status, (await r.text().catch(() => '')).slice(0, 200));
			return '';
		}
		const j = (await r.json()) as { choices?: { message?: { content?: unknown } }[] };
		const c = j.choices?.[0]?.message?.content;
		return typeof c === 'string' ? c.trim() : '';
	} catch (e) {
		console.error('[QUICK] failed', e);
		return '';
	}
}
