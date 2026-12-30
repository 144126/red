const SIDE = 320;

/** a picked photo → its middle square, small enough to save (about 20 KB) */
async function square(file: File): Promise<Blob> {
	const bmp = await createImageBitmap(file, { imageOrientation: 'from-image' });
	const side = Math.min(bmp.width, bmp.height);
	const c = document.createElement('canvas');
	c.width = c.height = SIDE;
	const g = c.getContext('2d')!;
	// a face sits above the middle of a tall photo, so crop from nearer the top
	const top = (bmp.height - side) * (bmp.height > bmp.width ? 0.3 : 0.5);
	g.imageSmoothingQuality = 'high';
	g.drawImage(bmp, (bmp.width - side) / 2, top, side, side, 0, 0, SIDE, SIDE);
	bmp.close();
	const as = (type: string) => new Promise<Blob | null>((r) => c.toBlob(r, type, 0.8));
	const webp = await as('image/webp');
	// Safari cannot write webp and quietly hands back a png
	const out = webp?.type === 'image/webp' ? webp : await as('image/jpeg');
	if (!out) throw new Error('unreadable');
	return out;
}

/** saves it as your picture and returns its url */
export async function save_face(file: File): Promise<string> {
	const r = await fetch('/api/face', { method: 'POST', body: await square(file) });
	if (!r.ok) throw new Error('not saved');
	return ((await r.json()) as { p: string }).p;
}
