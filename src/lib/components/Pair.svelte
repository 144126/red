<script lang="ts">
	import { onMount } from 'svelte';
	import Face from './Face.svelte';

	// Two people as two circles, sliding over each other as far as they are alike. With no
	// number yet they only touch.
	type One = { p?: string; i: string[] };
	let { a, b, m = null }: { a: One | null; b: One; m?: number | null } = $props();

	let near = $state(0); // 0 touching, 1 one on the other
	let shown = $state(0);

	onMount(() => {
		if (m === null) return;
		if (matchMedia('(prefers-reduced-motion: reduce)').matches) {
			near = m / 100;
			shown = m;
			return;
		}
		let frame = 0;
		const start = performance.now() + 350;
		const step = (t: number) => {
			const x = Math.min(1, Math.max(0, (t - start) / 1500));
			const eased = 1 - (1 - x) ** 4;
			near = (eased * m) / 100;
			shown = Math.round(eased * m);
			if (x < 1) frame = requestAnimationFrame(step);
		};
		frame = requestAnimationFrame(step);
		return () => cancelAnimationFrame(frame);
	});
</script>

<div class="pair" style="--near:{near}" aria-hidden="true">
	<div class="one a">
		{#if a}<Face p={a.p} words={a.i} />{:else}<span class="who">you</span>{/if}
	</div>
	<div class="one b"><Face p={b.p} words={b.i} /></div>
	<div class="one b lens"><i></i></div>
</div>
{#if m !== null}
	<p
		class="mt-6 text-center font-display text-[clamp(64px,22vw,104px)] leading-none font-medium tracking-[-0.05em] tabular-nums"
		aria-label="{m}% alike"
	>
		{shown}<span class="text-[0.5em] text-ink-soft">%</span>
	</p>
{/if}

<style>
	.pair {
		container-type: inline-size;
		position: relative;
		width: min(100%, 400px);
		aspect-ratio: 2;
		margin-inline: auto;
	}
	.one {
		position: absolute;
		top: 0;
		width: 50%;
		aspect-ratio: 1;
		border-radius: 50%;
	}
	.a {
		left: 0;
		transform: translateX(calc(var(--near) * 35%));
	}
	.b {
		left: 50%;
		transform: translateX(calc(var(--near) * -35%));
	}
	.lens {
		overflow: hidden;
	}
	.lens i {
		position: absolute;
		inset: 0;
		border-radius: 50%;
		background: var(--color-accent);
		opacity: 0.86;
		transform: translateX(calc(-100% + var(--near) * 70%));
	}
	.who {
		display: flex;
		height: 100%;
		align-items: center;
		justify-content: center;
		border-radius: 50%;
		border: 1.5px dashed var(--color-line-2);
		color: var(--color-mute);
		font-size: 17px;
	}
</style>
