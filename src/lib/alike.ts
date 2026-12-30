/** fewest words about yourself red can match on */
export const MIN_WORDS = 3;
/** red is for adults */
export const ADULT = 18;

/** enough to be matched, and old enough to be here */
export const is_ready = (u?: { i?: string[]; ag?: number } | null): boolean =>
	(u?.i?.length ?? 0) >= MIN_WORDS && (u?.ag ?? 0) >= ADULT;

/**
 * How alike two people are, as the number they see. The model scores complete strangers about
 * 0.42 and twins about 0.95, so the raw cosine would call everyone half alike. This curve was
 * set by eye on pairs of real-looking profiles: "cooking, church, hiking" with "3d animation,
 * blender, design" lands near 17, "football, afrobeats, anime" with "soccer, burna boy, naruto"
 * near 85.
 */
export const percent = (cosine: number): number =>
	Math.max(1, Math.min(99, Math.round(100 / (1 + Math.exp(-13 * (cosine - 0.545))))));

/** the words both people used, in the first one's spelling */
export function both(mine: string[] = [], theirs: string[] = []): string[] {
	const t = new Set(theirs.map((x) => x.trim().toLowerCase()));
	return mine.filter((x) => t.has(x.trim().toLowerCase()));
}

/** daily match pings go out in this utc hour: an evening from Dakar to Nairobi to Berlin */
export const PING_HOUR = 18;
