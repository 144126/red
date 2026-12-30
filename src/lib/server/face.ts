import { retrieve_one, set_payload, upsert, uuid_from, type QEnv } from './qdrant';
import { b64u, unb64u } from '../b64';

// A profile picture is a 320 px square the browser already shrank to about 20 KB, small enough
// to be a database row of its own. It never rides along with the person: grids load it by url.
const MAX = 60_000;

const point = (uid: string) => uuid_from(`face:${uid}`);

/** what the bytes really are; null for anything but webp or jpeg */
function sniff(b: Uint8Array): string | null {
	if (b[0] === 0xff && b[1] === 0xd8 && b[2] === 0xff) return 'image/jpeg';
	const tag = (o: number) => String.fromCharCode(...b.subarray(o, o + 4));
	return tag(0) === 'RIFF' && tag(8) === 'WEBP' ? 'image/webp' : null;
}

/** stores the picture and points the profile at it; null when it is not a small photo */
export async function put_face(env: QEnv, uid: string, raw: ArrayBuffer): Promise<string | null> {
	const b = new Uint8Array(raw);
	const y = b.length <= MAX ? sniff(b) : null;
	if (!y) return null;
	const d = Date.now();
	await upsert(env, [{ id: await point(uid), vector: {}, payload: { s: 'fc', b: b64u(b), y, d } }]);
	const url = `/face/${uid}?v=${d}`;
	await set_payload(env, uid, { p: url });
	return url;
}

export async function get_face(
	env: QEnv,
	uid: string
): Promise<{ b: Uint8Array; y: string } | null> {
	const p = (await retrieve_one(env, await point(uid)))?.payload;
	return p?.s === 'fc' ? { b: unb64u(String(p.b)), y: String(p.y) } : null;
}
