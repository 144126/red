<script lang="ts">
	// One person as a circle: their picture, or, with no picture, their own words. `m` is how
	// alike they are: the less alike, the less colour, so close ones stand out before you read.
	let {
		p,
		words = [],
		m,
		online = false,
		class: klass = ''
	}: { p?: string; words?: string[]; m?: number; online?: boolean; class?: string } = $props();

	let broken = $state(false);
	const shown = $derived(words.slice(0, 5));
	// type that fills the circle: fewer letters, bigger letters. cqw is 1% of the circle
	const size = $derived.by(() => {
		const all = shown.reduce((n, w) => n + w.length + 2, 0);
		const longest = Math.max(4, ...shown.map((w) => w.length));
		return Math.min(20, 118 / longest, 62 / Math.sqrt(Math.max(all, 6)));
	});
</script>

<span
	class="face relative block aspect-square w-full {klass}"
	style="--grey:{m === undefined ? 0 : Math.min(1, Math.max(0, (85 - m) / 55))}"
>
	{#if p && !broken}
		<img
			src={p}
			alt=""
			loading="lazy"
			decoding="async"
			referrerpolicy="no-referrer"
			class="h-full w-full rounded-full bg-panel-solid object-cover"
			onerror={() => (broken = true)}
		/>
	{:else}
		<span
			class="words flex h-full w-full flex-wrap content-center items-center justify-center overflow-hidden rounded-full bg-[#74131f] text-center text-ink"
			style="--size:{size}cqw"
		>
			{#each shown as w (w)}<span class="max-w-full truncate">{w}</span>{/each}
		</span>
	{/if}
	{#if online}
		<span
			class="absolute right-[7%] bottom-[7%] h-[13%] max-h-4 w-[13%] max-w-4 rounded-full border-2 border-base bg-emerald-400"
			aria-label="online"
			role="img"
		></span>
	{/if}
</span>

<style>
	.face {
		container-type: inline-size;
	}
	img,
	.words {
		filter: grayscale(var(--grey));
	}
	.words {
		padding: 11%;
		column-gap: 0.55em;
		font-size: var(--size);
		line-height: 1.22;
		letter-spacing: -0.02em;
	}
</style>
