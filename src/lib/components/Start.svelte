<script lang="ts">
	import { onMount } from 'svelte';
	import { ArrowRight, X } from '@lucide/svelte';
	import { ADULT, MIN_WORDS } from '$lib/alike';
	import Face from './Face.svelte';

	// The front door: your words fill a circle, and the circle is who you are here until you add
	// a picture. Asks only for what is missing.
	let {
		words = [],
		age,
		title = 'what are you into?',
		line = 'drop a few words. red finds the people who’d drop the same ones.',
		go = 'show me my people',
		signed_in = false,
		beside,
		ondone
	}: {
		words?: string[];
		age?: number;
		title?: string;
		line?: string;
		go?: string;
		signed_in?: boolean;
		/** someone to be compared with, drawn touching your circle */
		beside?: { p?: string; i: string[] };
		ondone: () => void | Promise<void>;
	} = $props();

	// things a person says about themselves, not a list of hobbies: half of them are how you are
	const IDEAS =
		'football,anime,night owl,music,overthinker,gym,cooking,introvert,movies,gaming,faith,coding,voice notes,fashion,reading,business,dancing,bad jokes,photography,travel,art,early bird,dogs,cats,crypto,singing,k-drama,basketball,writing,long walks,extrovert,cars,design,memes,nursing,hair,3d animation,poetry'.split(
			','
		);

	// svelte-ignore state_referenced_locally
	let mine = $state<string[]>([...words]);
	let typed = $state('');
	// svelte-ignore state_referenced_locally
	let years = $state(age ? String(age) : '');
	let ideas = $state(IDEAS.slice(0, 11));
	let busy = $state(false);
	let err = $state('');
	let minor = $state(false);
	let box = $state<HTMLInputElement>();
	let age_box = $state<HTMLInputElement>();

	const missing = $derived(Math.max(0, MIN_WORDS - mine.length));
	const has = (w: string) => mine.some((x) => x.toLowerCase() === w.toLowerCase());
	// once there is enough, the ideas make room for the last question and the button
	const offered = $derived(ideas.filter((w) => !has(w)).slice(0, missing ? 11 : 5));
	// the same rule as Face: fewer letters, bigger letters
	const size = $derived(
		Math.max(
			5.2,
			Math.min(
				13,
				100 / Math.max(6, ...mine.map((w) => w.length)),
				66 /
					Math.sqrt(
						Math.max(
							8,
							mine.reduce((n, w) => n + w.length + 2, 0)
						)
					)
			)
		)
	);

	onMount(() => {
		// a different handful each visit, or everyone ends up the same six words
		ideas = [...IDEAS].sort(() => Math.random() - 0.5).slice(0, 11);
	});

	function add(raw: string) {
		for (const w of raw.split(/[,\n]/).map((x) => x.trim().slice(0, 40)))
			if (w && !has(w) && mine.length < 30) mine.push(w);
	}
	function typed_in() {
		if (/[,\n]/.test(typed)) commit();
	}
	function commit() {
		add(typed);
		typed = '';
	}
	function pick(w: string) {
		add(w);
		// a new idea takes the tapped one's place, so the row never runs dry
		const next = IDEAS.find((x) => !ideas.includes(x) && !has(x));
		ideas = ideas.flatMap((x) => (x === w ? (next ? [next] : []) : [x]));
	}

	async function save(e: Event) {
		e.preventDefault();
		commit();
		err = '';
		if (mine.length < MIN_WORDS) return box?.focus();
		if (!years.trim()) return age_box?.focus();
		const n = Number(years);
		if (!Number.isInteger(n) || n < 1 || n > 120) return void (err = 'how old are you?');
		busy = true;
		const r = await fetch('/api/profile', {
			method: 'POST',
			headers: { 'content-type': 'application/json' },
			body: JSON.stringify({
				interests: $state.snapshot(mine),
				age: n,
				tz: Intl.DateTimeFormat().resolvedOptions().timeZone
			})
		}).catch(() => null);
		busy = false;
		if (r?.ok) return void (await ondone());
		const why = (await r?.json().catch(() => null)) as { message?: string } | null;
		if (why?.message === 'minor') minor = true;
		else err = 'that didn’t save. check your connection and try again.';
	}
</script>

{#if minor}
	<section class="mx-auto flex max-w-[420px] flex-col items-center gap-3 py-24 text-center">
		<h1 class="display text-[30px]">red is for adults.</h1>
		<p class="text-[14px] text-ink-soft">you have to be 18 to meet people here. come back then.</p>
	</section>
{:else}
	<form class="mx-auto flex w-full max-w-[460px] flex-col items-center gap-4.5" onsubmit={save}>
		<header class="text-center">
			<h1 class="display text-[clamp(30px,8.4vw,44px)]">{title}</h1>
			<p class="mx-auto mt-3 max-w-[34ch] text-[14.5px] leading-[1.5] text-ink-soft">{line}</p>
		</header>

		<div class="flex w-full justify-center">
			<div class="orb" class:full={!missing} class:half={beside} style="--size:{size}cqw">
				<div class="inner">
					{#each mine as w (w)}
						<button
							type="button"
							class="word"
							aria-label="remove {w}"
							onclick={() => (mine = mine.filter((x) => x !== w))}>{w}</button
						>
					{/each}
					{#if !mine.length}<span class="text-mute">you</span>{/if}
				</div>
			</div>
			{#if beside}<div class="w-1/2 max-w-[190px]"><Face p={beside.p} words={beside.i} /></div>{/if}
		</div>

		<div class="relative w-full">
			<input
				bind:this={box}
				bind:value={typed}
				oninput={typed_in}
				onkeydown={(e) => {
					if (e.key !== 'Enter' || !typed.trim()) return;
					e.preventDefault();
					commit();
				}}
				maxlength="200"
				autocapitalize="none"
				autocomplete="off"
				enterkeyhint="done"
				aria-label="a word about you"
				placeholder="type anything about you"
				class="big"
			/>
			{#if typed.trim()}
				<button type="button" class="btn btn-amber absolute top-1.5 right-1.5 h-10" onclick={commit}
					>add</button
				>
			{/if}
		</div>

		{#if !missing && !(age && age >= ADULT)}
			<label class="flex items-center gap-3 text-[14.5px] text-ink-soft">
				your age
				<input
					bind:this={age_box}
					bind:value={years}
					inputmode="numeric"
					maxlength="3"
					autocomplete="off"
					class="big !w-20 text-center"
				/>
			</label>
		{/if}

		<div class="flex flex-wrap justify-center gap-2" aria-label="ideas">
			{#each offered as w (w)}
				<button type="button" class="btn min-h-10 text-[13.5px]" onclick={() => pick(w)}>{w}</button
				>
			{/each}
		</div>

		{#if err}<p class="flex items-center gap-1.5 text-[13px] text-danger" role="alert">
				<X size={13} />{err}
			</p>{/if}

		<button
			class="btn btn-amber h-13 w-full text-[16px]"
			class:pin={!missing}
			disabled={busy || !!missing}
		>
			{#if missing}{missing} more to go{:else if busy}one second…{:else}{go}<ArrowRight
					size={17}
				/>{/if}
		</button>
		{#if !signed_in}
			<a class="text-[13px] text-mute underline underline-offset-4" href="/login"
				>i have an account</a
			>
		{/if}
	</form>
{/if}

<style>
	.orb {
		container-type: inline-size;
		width: min(54vw, 220px);
		aspect-ratio: 1;
		border-radius: 50%;
		border: 1.5px dashed var(--color-line-2);
		transition:
			background 0.5s var(--ease-studio),
			border-color 0.5s var(--ease-studio);
		view-transition-name: me;
	}
	.orb.half {
		width: min(50%, 190px);
	}
	.orb.full {
		background: var(--color-accent);
		border: 1.5px solid var(--color-accent);
	}
	.inner {
		display: flex;
		flex-wrap: wrap;
		align-content: center;
		justify-content: center;
		align-items: center;
		width: 100%;
		height: 100%;
		padding: 11%;
		column-gap: 0.6em;
		overflow: hidden;
		border-radius: 50%;
		font-size: var(--size);
		line-height: 1.25;
		letter-spacing: -0.02em;
	}
	.word {
		max-width: 100%;
		overflow: hidden;
		text-overflow: ellipsis;
		white-space: nowrap;
		animation: drop 0.45s var(--ease-studio) both;
	}
	.word:hover {
		text-decoration: line-through;
	}
	@keyframes drop {
		from {
			opacity: 0;
			transform: scale(1.6);
		}
	}
	@media (prefers-reduced-motion: reduce) {
		.word {
			animation: none;
		}
	}
	.pin {
		position: sticky;
		bottom: 12px;
		z-index: 10;
	}
	.big {
		height: 52px;
		border-radius: 999px;
		padding-inline: 20px;
		font-size: 16px;
	}
</style>
