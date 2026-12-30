<script lang="ts">
	import { onMount } from 'svelte';
	import { goto, invalidateAll } from '$app/navigation';
	import LocationPicker from '$lib/LocationPicker.svelte';
	import Checkbox from '$lib/components/Checkbox.svelte';
	import Select from '$lib/components/Select.svelte';
	import Modal from '$lib/components/Modal.svelte';
	import Face from '$lib/components/Face.svelte';
	import Interests from '$lib/components/Interests.svelte';
	import {
		BellRing,
		Camera,
		Check,
		Link2,
		LoaderCircle,
		Plus,
		Search,
		SlidersHorizontal
	} from '@lucide/svelte';
	import { PING_HOUR } from '$lib/alike';
	import { save_face } from '$lib/photo';
	import { share_link, match_link, MATCH_TEXT } from '$lib/share';
	import { push_on, push_state } from '$lib/push-client';
	import type { Person } from '$lib/server/people';

	// Faces and a number, nothing else: you go by the look of someone and by how alike you are.
	// Names wait until you talk.
	let { me }: { me: { id: string; u: string; p?: string; i: string[]; guest: boolean } } = $props();

	// svelte-ignore state_referenced_locally
	let face = $state(me.p);
	let found = $state<Person[] | null>(null);
	let failed = $state(false);
	let busy = $state(false);
	let q = $state('');
	let asked = $state(''); // the search the faces on screen answer
	let gender = $state('');
	let age_min = $state('');
	let age_max = $state('');
	let country = $state('');
	let region = $state('');
	let online = $state(false);
	let filters = $state(false);
	let open = $state<Person | null>(null);
	let showing = $state(false);
	let mine = $state(false);
	let picker = $state<HTMLInputElement>();
	let photo = $state<'' | 'busy' | 'bad'>('');
	let copied = $state(false);
	let bell = $state<'off' | 'busy' | 'on' | 'blocked' | 'ios' | 'none'>('none');
	let gone = $state('');

	const n_filters = $derived(
		[gender, age_min, age_max, country, region, online].filter(Boolean).length
	);
	const narrowed = $derived(!!asked || !!n_filters);
	// empty circles: a small crowd still looks like a place with room in it. The first cell is you
	const holes = $derived(found && !narrowed ? Math.max(0, 8 - found.length) : 0);
	const ring_at = new Date(new Date().setUTCHours(PING_HOUR, 0, 0, 0)).toLocaleTimeString([], {
		hour: 'numeric',
		minute: '2-digit'
	});

	async function load() {
		busy = true;
		failed = false;
		const p = new URLSearchParams();
		for (const [k, v] of Object.entries({ q: q.trim(), gender, age_min, age_max, country }))
			if (v) p.set(k, String(v));
		if (region) p.set('state', region);
		if (online) p.set('online', '1');
		const r = await fetch(`/api/people?${p}`).catch(() => null);
		busy = false;
		if (!r?.ok) return void (failed = true);
		found = ((await r.json()) as { r: Person[] }).r;
		asked = q.trim();
	}

	onMount(() => {
		load();
		push_state().then((s) => (bell = s === 'unsupported' ? 'none' : s));
	});

	async function ring() {
		bell = 'busy';
		const r = await push_on().catch(() => ({ ok: false, reason: 'blocked' }) as const);
		bell = r.ok ? 'on' : r.reason === 'ios-needs-install' ? 'ios' : 'blocked';
	}

	async function share() {
		copied = (await share_link(match_link(location.origin, me.u), MATCH_TEXT)) === 'copied';
		if (copied) setTimeout(() => (copied = false), 2400);
	}

	async function pick(e: Event) {
		const el = e.currentTarget as HTMLInputElement;
		const file = el.files?.[0];
		el.value = '';
		if (!file) return;
		photo = 'busy';
		try {
			face = await save_face(file);
			photo = '';
		} catch {
			photo = 'bad';
		}
	}

	const opener = (x: Person) => (x.b.length ? `we both said ${x.b[0]}. you first.` : '');
	const talk = (x: Person) =>
		goto(`/chat/${x.id}${x.b.length ? `?say=${encodeURIComponent(opener(x))}` : ''}`);

	async function hide(x: Person, report: boolean) {
		const post = (url: string, body: unknown) =>
			fetch(url, {
				method: 'POST',
				headers: { 'content-type': 'application/json' },
				body: JSON.stringify(body)
			}).catch(() => null);
		if (report) post('/api/report', { peer: x.id, reason: 'from the people grid' });
		const r = await post('/api/hide', { id: x.id });
		if (!r?.ok) return void (gone = 'that didn’t work. try again.');
		found = (found ?? []).filter((y) => y.id !== x.id);
		showing = false;
	}

	function show(x: Person) {
		open = x;
		gone = '';
		showing = true;
	}
</script>

<section class="mx-auto w-full max-w-[640px]">
	<div class="flex gap-2">
		<div class="relative min-w-0 flex-1">
			<Search
				size={16}
				class="pointer-events-none absolute top-1/2 left-4 -translate-y-1/2 text-mute"
			/>
			<input
				class="h-12 rounded-full pr-4 pl-11"
				type="search"
				enterkeyhint="search"
				placeholder="look for anything"
				aria-label="look for people"
				bind:value={q}
				onkeydown={(e) => e.key === 'Enter' && (e.currentTarget.blur(), load())}
			/>
		</div>
		<button
			class="btn relative h-12 w-12 !px-0"
			onclick={() => (filters = true)}
			aria-label="filters"
			title="filters"
		>
			<SlidersHorizontal size={17} />
			{#if n_filters}<span
					class="absolute -top-1 -right-1 flex h-[18px] min-w-[18px] items-center justify-center rounded-full bg-accent px-1 text-[10px] font-semibold text-accent-ink"
					>{n_filters}</span
				>{/if}
		</button>
	</div>

	<ul class="faces mt-6" class:dim={busy && found} aria-label="people like you">
		{#if !narrowed}
			<li>
				<button class="cell" onclick={() => (mine = true)} aria-label="you">
					<span class="me relative block"
						><Face p={face} words={me.i} />
						{#if !face}<span
								class="absolute right-0 bottom-0 flex h-8 w-8 items-center justify-center rounded-full border-2 border-base bg-ink text-base"
								><Camera size={14} /></span
							>{/if}
					</span>
					<span class="text-mute">you</span>
				</button>
			</li>
		{/if}
		{#if found}
			{#each found as x, i (x.id)}
				<li class="reveal" style="--i:{Math.min(i, 12)}">
					<button
						class="cell"
						onclick={() => show(x)}
						aria-label={x.m === undefined ? 'someone new' : `${x.m}% like you`}
					>
						<Face p={x.p} words={x.i} m={x.m} online={x.o} />
						<span
							>{#if x.m === undefined}new{:else}{x.m}<small>%</small>{/if}</span
						>
					</button>
				</li>
			{/each}
			{#each { length: holes }, i (i)}
				<li>
					<button class="cell" onclick={share} aria-label="bring a friend">
						<span class="hole" style="--n:{i}"
							>{#if i === 0}<Plus size={22} />{/if}</span
						>
						<span class="text-mute">{i === 0 ? 'a friend?' : ''}&nbsp;</span>
					</button>
				</li>
			{/each}
		{:else if !failed}
			{#each { length: 8 }, i (i)}<li>
					<span class="cell"><span class="hole wait" style="--n:{i}"></span></span>
				</li>{/each}
		{/if}
	</ul>

	{#if failed}
		<p class="mt-6 text-center text-[14px] text-ink-soft">
			couldn’t load people.
			<button class="text-accent underline underline-offset-4" onclick={load}>try again</button>
		</p>
	{:else if found && !found.length}
		<p class="mx-auto mt-7 max-w-[36ch] text-center text-[15px] leading-[1.5] text-ink-soft">
			{narrowed
				? 'nobody like that yet. try fewer filters, or another word.'
				: 'you’re early. everyone who joins after this gets checked against you.'}
		</p>
	{/if}

	<div class="mt-9 flex flex-col items-stretch gap-2.5">
		<button class="btn btn-amber h-13 text-[15.5px]" onclick={share}>
			{#if copied}<Check size={17} />link copied{:else}<Link2 size={17} />how alike are you and a
				friend?{/if}
		</button>
		{#if bell === 'on'}
			<p class="flex items-center justify-center gap-2 py-2 text-[13.5px] text-ink-soft">
				<BellRing size={14} /> once a day at {ring_at}, only if someone new fits you.
			</p>
		{:else if bell === 'off' || bell === 'busy'}
			<button class="btn h-13 text-[15.5px]" onclick={ring} disabled={bell === 'busy'}>
				<BellRing size={16} />tell me when someone like me joins
			</button>
		{:else if bell === 'ios'}
			<p class="py-2 text-center text-[13.5px] text-ink-soft">
				on iphone: tap share, then “add to home screen”, and open red from there.
			</p>
		{:else if bell === 'blocked'}
			<p class="py-2 text-center text-[13.5px] text-ink-soft">
				notifications are blocked. allow them for red in your browser settings.
			</p>
		{/if}
	</div>
</section>

<Modal bind:open={showing} title={open?.m === undefined ? 'someone new' : `${open.m}% like you`}>
	{#if open}
		{@const x = open}
		<div class="flex flex-col items-center gap-5 py-3 text-center">
			<div class="w-[min(56vw,220px)]"><Face p={x.p} words={x.i} online={x.o} /></div>
			{#if x.ag || x.pl}
				<p class="text-[14px] text-ink-soft">{[x.ag, x.pl].filter(Boolean).join(' · ')}</p>
			{/if}
			<div class="flex flex-wrap justify-center gap-2">
				{#each [...x.b, ...x.i.filter((w) => !x.b.includes(w))] as w (w)}
					<span
						class="rounded-full px-3.5 py-1.5 text-[13.5px] {x.b.includes(w)
							? 'bg-accent text-accent-ink'
							: 'bg-white/6 text-ink-soft'}">{w}</span
					>
				{/each}
			</div>
			{#if x.a}<p class="max-w-[44ch] text-[14px] leading-[1.55] text-ink-soft">{x.a}</p>{/if}
			<button class="btn btn-amber h-13 w-full text-[16px]" onclick={() => talk(x)}>say hi</button>
			<div class="flex gap-6 text-[12.5px] text-mute">
				<button class="min-h-9" onclick={() => hide(x, false)}>hide</button>
				<button class="min-h-9" onclick={() => hide(x, true)}>report</button>
			</div>
			{#if gone}<p class="text-[13px] text-danger" role="alert">{gone}</p>{/if}
		</div>
	{/if}
</Modal>

<Modal bind:open={mine} title="you" onclose={() => (invalidateAll(), load())}>
	<div class="flex flex-col items-center gap-5 py-3">
		<button
			class="relative w-[min(48vw,190px)]"
			onclick={() => picker?.click()}
			aria-label="choose a photo"
		>
			<Face p={face} words={me.i} />
			{#if photo === 'busy'}<span
					class="absolute inset-0 flex items-center justify-center rounded-full bg-black/60"
					><LoaderCircle size={26} class="animate-spin" /></span
				>{/if}
		</button>
		<input bind:this={picker} type="file" accept="image/*" class="hidden" onchange={pick} />
		<div class="flex flex-wrap justify-center gap-2">
			<button
				class="btn h-11 text-[14px]"
				onclick={() => picker?.click()}
				disabled={photo === 'busy'}
			>
				<Camera size={15} />{face ? 'change photo' : 'add a photo'}
			</button>
			{#if me.guest}<a class="btn h-11 text-[14px]" href="/google?next=/find">use my google photo</a
				>{/if}
		</div>
		{#if photo === 'bad'}<p class="text-[13px] text-danger">
				that photo didn’t work. try another.
			</p>{/if}
		{#if me.guest}
			<p class="max-w-[34ch] text-center text-[13px] leading-[1.5] text-mute">
				signing in with google also keeps your chats if you lose this phone.
			</p>
		{/if}
		<div class="w-full"><Interests value={me.i} /></div>
	</div>
</Modal>

<Modal bind:open={filters} title="filters">
	<div class="filters flex flex-col gap-4">
		<Select
			bind:value={gender}
			aria-label="gender"
			placeholder="any gender"
			options={[
				{ value: 'm', label: 'male' },
				{ value: 'f', label: 'female' },
				{ value: 'o', label: 'other' }
			]}
		/>
		<div class="flex gap-3">
			<input
				type="number"
				min="18"
				placeholder="age from"
				bind:value={age_min}
				aria-label="age from"
			/>
			<input type="number" min="18" placeholder="to" bind:value={age_max} aria-label="age to" />
		</div>
		<LocationPicker bind:country bind:region showCity={false} anyLabel="any country" />
		<Checkbox bind:checked={online} label="online now" />
	</div>
	<div class="mt-6 flex items-center gap-3 border-t border-line pt-5">
		<button
			class="btn"
			onclick={() => {
				gender = age_min = age_max = country = region = '';
				online = false;
			}}>clear</button
		>
		<button class="btn btn-amber ml-auto" onclick={() => ((filters = false), load())}>apply</button>
	</div>
</Modal>

<style>
	.faces {
		display: grid;
		grid-template-columns: repeat(3, minmax(0, 1fr));
		gap: 22px 16px;
		transition: opacity 0.3s;
	}
	.faces.dim {
		opacity: 0.45;
	}
	@media (min-width: 560px) {
		.faces {
			grid-template-columns: repeat(4, minmax(0, 1fr));
			gap: 28px 24px;
		}
	}
	.cell {
		border-radius: 24px;
		display: flex;
		width: 100%;
		flex-direction: column;
		align-items: center;
		gap: 8px;
		font-size: 17px;
		font-weight: 500;
		letter-spacing: -0.02em;
		font-variant-numeric: tabular-nums;
		transition: transform 0.25s var(--ease-studio);
	}
	.cell small {
		margin-left: 1px;
		font-size: 0.72em;
		color: var(--color-ink-soft);
	}
	button.cell:active {
		transform: scale(0.95);
	}
	.me {
		width: 100%;
		view-transition-name: me;
	}
	.hole {
		display: flex;
		align-items: center;
		justify-content: center;
		width: 100%;
		aspect-ratio: 1;
		border-radius: 50%;
		border: 1.5px dashed var(--color-line-2);
		color: var(--color-ink-soft);
		opacity: calc(1 - var(--n) * 0.1);
	}
	.wait {
		animation: wait 1.4s ease-in-out infinite;
		animation-delay: calc(var(--n) * 90ms);
	}
	@keyframes wait {
		50% {
			opacity: 0.2;
		}
	}
</style>
