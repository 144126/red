/** opens the phone's share sheet, or copies the link where there is none */
export async function share_link(url: string, text: string): Promise<'shared' | 'copied' | null> {
	try {
		if (navigator.share) {
			await navigator.share({ text, url });
			return 'shared';
		}
		await navigator.clipboard.writeText(`${text} ${url}`);
		return 'copied';
	} catch {
		// closing the share sheet lands here too, and is not a failure
		return null;
	}
}

export const match_link = (origin: string, username: string) => `${origin}/m/${username}`;
export const MATCH_TEXT = 'how alike are we? add a few words and see.';
