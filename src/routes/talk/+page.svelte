<script lang="ts">
	import { invalidateAll } from '$app/navigation';
	import Start from '$lib/components/Start.svelte';
	import Talk from '$lib/components/Talk.svelte';
	let { data } = $props();
</script>

<svelte:head>
	<link rel="canonical" href="https://red9.me/talk" />
	<title>red — talk to someone</title>
	<meta
		name="description"
		content="one tap to a voice or video talk with someone who sees things like you."
	/>
</svelte:head>

{#if data.ready}
	<Talk {data} />
{:else}
	<Start
		words={data.interests}
		age={data.age}
		go="find me someone to talk to"
		signed_in={!!data.me && !data.me.guest}
		ondone={() => invalidateAll()}
	/>
{/if}
