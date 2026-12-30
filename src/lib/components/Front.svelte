<script lang="ts">
	import { tick } from 'svelte';
	import { invalidateAll } from '$app/navigation';
	import Start from './Start.svelte';
	import People from './People.svelte';

	// Until someone has said who they are, the front door; after that, the people. Your circle
	// of words becomes your place in the grid.
	type Me = { id: string; u: string; p?: string; i: string[]; guest: boolean };
	let { data }: { data: { ready: boolean; me: Me | null; interests: string[]; age?: number } } =
		$props();

	async function done() {
		const next = async () => {
			await invalidateAll();
			await tick();
			document.querySelector('main')?.scrollTo(0, 0);
		};
		if (!document.startViewTransition) return next();
		await document.startViewTransition(next).updateCallbackDone;
	}
</script>

{#if data.ready && data.me}
	<People me={data.me} />
{:else}
	<Start
		words={data.interests}
		age={data.age}
		signed_in={!!data.me && !data.me.guest}
		ondone={done}
	/>
{/if}
