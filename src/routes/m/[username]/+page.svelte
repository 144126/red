<script lang="ts">
	import { invalidateAll } from '$app/navigation';
	import { Check, Link2 } from '@lucide/svelte';
	import Pair from '$lib/components/Pair.svelte';
	import Start from '$lib/components/Start.svelte';
	import { match_link, MATCH_TEXT, share_link } from '$lib/share';

	let { data } = $props();
	let copied = $state(false);

	async function share() {
		if (!data.me) return;
		copied = (await share_link(match_link(location.origin, data.me.u), MATCH_TEXT)) === 'copied';
		if (copied) setTimeout(() => (copied = false), 2400);
	}
</script>

<svelte:head>
	<title>how alike are we? · red</title>
	<meta name="robots" content="noindex" />
	<meta name="description" content="add a few words about yourself and see." />
	<meta property="og:title" content="how alike are we?" />
	<meta property="og:description" content="add a few words about yourself and see." />
	<meta property="og:image" content="{data.o}/alike.png" />
	<meta property="og:image:width" content="1200" />
	<meta property="og:image:height" content="630" />
	<meta name="twitter:card" content="summary_large_image" />
</svelte:head>

{#if data.mine}
	<section class="mx-auto flex max-w-[460px] flex-col items-center gap-6 pt-4 text-center">
		<Pair a={null} b={data.them} />
		<h1 class="display text-[clamp(28px,8vw,40px)]">this is your link.</h1>
		<p class="max-w-[34ch] text-[14.5px] leading-[1.5] text-ink-soft">
			send it to anyone. they add a few words and you both find out how alike you are.
		</p>
		{@render send()}
	</section>
{:else if !data.ready}
	<Start
		title="how alike are we?"
		line="add a few words about yourself. you’ll see the number right after."
		go="show me"
		words={data.me?.i}
		age={data.me?.ag}
		signed_in={!!data.me}
		beside={data.them}
		ondone={() => invalidateAll()}
	/>
{:else}
	<section class="mx-auto flex max-w-[460px] flex-col items-center text-center">
		<Pair a={data.me} b={data.them} m={data.m} />
		<h1 class="mt-3 text-[17px] text-ink-soft">
			{data.m === null ? 'couldn’t work it out just now. reload in a minute.' : 'you two'}
		</h1>
		{#if data.both.length}
			<div class="mt-6 flex flex-wrap justify-center gap-2" aria-label="you both said">
				{#each data.both as w (w)}<span
						class="rounded-full bg-accent px-3.5 py-1.5 text-[13.5px] text-accent-ink">{w}</span
					>{/each}
			</div>
		{/if}
		<div class="mt-9 flex w-full flex-col gap-2.5">
			<a
				class="btn btn-amber h-13 text-[16px]"
				href="/chat/{data.them.id}{data.both.length
					? `?say=${encodeURIComponent(`we both said ${data.both[0]}. you first.`)}`
					: ''}">say hi</a
			>
			{@render send()}
			<a class="btn h-13 text-[15.5px]" href="/find">see who else is like you</a>
		</div>
	</section>
{/if}

{#snippet send()}
	<button class="btn h-13 w-full text-[15.5px] {data.mine ? 'btn-amber' : ''}" onclick={share}>
		{#if copied}<Check size={16} />link copied{:else}<Link2 size={16} />send your own link{/if}
	</button>
{/snippet}
