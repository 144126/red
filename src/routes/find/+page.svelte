<script lang="ts">
	import Front from '$lib/components/Front.svelte';
	let { data } = $props();
</script>

<svelte:head>
	<link rel="canonical" href="https://red9.me/find" />
	<title>people like you · red</title>
	<meta
		name="description"
		content="add a few words about yourself and see who on red is most like you. no account needed. 18 and over."
	/>
</svelte:head>

<Front {data} />
