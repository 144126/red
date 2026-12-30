<script lang="ts">
	import Front from '$lib/components/Front.svelte';
	let { data } = $props();
</script>

<svelte:head>
	<title>red — find people like you</title>
	<meta
		name="description"
		content="add a few words about yourself and see who is most like you. chat, voice and video, free. 18 and over."
	/>
	<link rel="canonical" href="{data.o}/" />
	<meta property="og:type" content="website" />
	<meta property="og:site_name" content="red" />
	<meta name="twitter:card" content="summary_large_image" />
	<meta property="og:title" content="red — find people like you" />
	<meta
		property="og:description"
		content="add a few words about yourself and see who is most like you. chat, voice and video, free. 18 and over."
	/>
	<meta property="og:url" content="{data.o}/" />
	<meta property="og:image" content="{data.o}/alike.png" />
	{@html `<script type="application/ld+json">${JSON.stringify({
		'@context': 'https://schema.org',
		'@graph': [
			{
				'@type': 'WebApplication',
				'@id': 'https://red9.me/#app',
				url: 'https://red9.me/',
				name: 'red',
				description:
					'find people like you from a few words about yourself, then chat, call or play.',
				applicationCategory: 'SocialNetworkingApplication',
				operatingSystem: 'Any'
			},
			{
				'@type': 'Organization',
				'@id': 'https://red9.me/#org',
				name: 'red',
				url: 'https://red9.me/',
				contactPoint: [
					{
						'@type': 'ContactPoint',
						contactType: 'customer support',
						url: 'https://red9.me/contact'
					}
				],
				address: { '@type': 'PostalAddress', addressCountry: 'NG' }
			}
		]
	}).replace(/</g, '\u003c')}</script>`}
</svelte:head>

<Front {data} />
