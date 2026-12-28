<!-- SPDX-License-Identifier: AGPL-3.0-or-later -->
<!-- Parts for someone without an account, a substitute for a concert, until a day. -->
<script lang="ts">
	import { api, message, type EnsembleDetail, type GuestLink, type Part } from '#lib/api/index.js';
	import { formatDate, inDays } from '#lib/dates.js';
	import { confirm } from '#lib/dialog.svelte.js';
	import { plural, t } from '#lib/i18n/index.svelte.js';
	import Select from '#lib/components/Select.svelte';

	let { detail }: { detail: EnsembleDetail } = $props();

	const ensemble = $derived(detail.ensemble.id);
	let links = $state<GuestLink[]>([]);
	let name = $state('');
	let until = $state(inDays(30));
	let work = $state('');
	let parts = $state<Part[]>([]);
	/** By id, over all works. */
	let chosen = $state<Record<string, string>>({});
	let made = $state<{ url: string; name: string } | null>(null);
	let copied = $state(false);
	let busy = $state(false);
	let error = $state('');

	const count = $derived(Object.keys(chosen).length);
	const title = $derived(detail.works.find((one) => one.id === work)?.title ?? '');

	async function load() {
		const { data, error: failure } = await api.GET('/notenwart/api/v1/ensembles/{ensemble}/guest-links', {
			params: { path: { ensemble } }
		});
		if (data) links = data;
		else error = message(failure);
	}

	// Works that went took their parts out of the links.
	$effect(() => {
		void detail;
		void load();
	});

	async function chooseWork(wanted: string) {
		parts = [];
		const { data, error: failure } = await api.GET('/notenwart/api/v1/works/{work}', {
			params: { path: { work: wanted } }
		});
		// Another may have been chosen meanwhile.
		if (work !== wanted) return;
		if (data) parts = data.parts;
		else error = message(failure);
	}

	function toggle(part: Part, on: boolean) {
		if (on) chosen[part.id] = `${title}: ${part.label}`;
		else delete chosen[part.id];
	}

	async function add(event: SubmitEvent) {
		event.preventDefault();
		busy = true;
		error = '';
		const { data, error: failure } = await api.POST('/notenwart/api/v1/ensembles/{ensemble}/guest-links', {
			params: { path: { ensemble } },
			body: { name, parts: Object.keys(chosen), expires_on: until }
		});
		busy = false;
		if (!data) {
			error = message(failure);
			return;
		}
		made = { url: data.url, name };
		copied = false;
		name = '';
		chosen = {};
		work = '';
		parts = [];
		await load();
	}

	async function copy(url: string) {
		copied = await navigator.clipboard.writeText(url).then(
			() => true,
			() => false
		);
	}

	async function revoke(link: GuestLink) {
		const sure = await confirm({
			title: t('Stop the link for {name}?', { name: link.name }),
			message: t('It opens nothing from then on. What was saved from it stays where it is.'),
			confirm: t('Stop link'),
			danger: true
		});
		if (!sure) return;
		error = '';
		const { error: failure } = await api.DELETE('/notenwart/api/v1/guest-links/{link}', {
			params: { path: { link: link.id } }
		});
		if (failure) error = message(failure);
		await load();
	}
</script>

<section>
	<h2>{t('Guest links')}</h2>
	<p class="muted">
		{t('Parts for someone without an account, for example a substitute. Whoever has the link sees these parts until the day you choose.')}
	</p>
	{#if made}
		<div class="made" role="status">
			<p>{t('The link for {name}. It is shown only now, so copy it and pass it on:', { name: made.name })}</p>
			<div class="row">
				<input readonly value={made.url} aria-label={t('Link')} onfocus={(event) => event.currentTarget.select()} />
				<button class="primary" onclick={() => made && copy(made.url)}>{copied ? t('Copied') : t('Copy')}</button>
				<button onclick={() => (made = null)}>{t('Done')}</button>
			</div>
		</div>
	{/if}
	{#if links.length}
		<ul>
			{#each links as link (link.id)}
				<li class:over={link.expired || link.revoked}>
					<span>
						<strong>{link.name}</strong> – {plural(link.parts, '{n} part', '{n} parts')} ·
						{#if link.revoked}{t('stopped')}{:else if link.expired}{t('ended on {day}', {
								day: formatDate(link.expires_on)
							})}{:else}{t('until {day}', { day: formatDate(link.expires_on) })}{/if}
						<span class="muted">
							· {link.last_used_on
								? t('last opened on {day}', { day: formatDate(link.last_used_on) })
								: t('not opened yet')}
						</span>
					</span>
					{#if !link.expired && !link.revoked}
						<button class="link danger" onclick={() => revoke(link)}>{t('Stop link')}</button>
					{/if}
				</li>
			{/each}
		</ul>
	{/if}
	{#if detail.works.length}
		<form onsubmit={add}>
			<div class="row">
				<label>
					{t('For whom')}
					<input bind:value={name} maxlength="120" required />
				</label>
				<label>
					{t('Until')}
					<input type="date" bind:value={until} min={inDays(0)} max={inDays(365)} required />
				</label>
			</div>
			<Select
				bind:value={work}
				label={t('Work')}
				placeholder={t('Work …')}
				options={detail.works.map((w) => ({ value: w.id, label: w.title, hint: w.composer ?? undefined }))}
				onchange={chooseWork}
			/>
			{#if parts.length}
				<fieldset>
					<legend>{t('Parts of {title}', { title })}</legend>
					{#each parts as part (part.id)}
						<label class="check">
							<input
								type="checkbox"
								checked={part.id in chosen}
								onchange={(event) => toggle(part, event.currentTarget.checked)}
							/>
							{part.label}
						</label>
					{/each}
				</fieldset>
			{/if}
			{#if count}
				<ul class="chosen" aria-label={t('Chosen parts')}>
					{#each Object.entries(chosen) as [id, label] (id)}
						<li>
							{label}
							<button type="button" class="link" onclick={() => delete chosen[id]}>{t('Remove')}</button>
						</li>
					{/each}
				</ul>
			{/if}
			<button class="primary" disabled={busy || !count || !name.trim()}>{t('Make link')}</button>
		</form>
	{:else}
		<p class="muted">{t('Give the ensemble works first.')}</p>
	{/if}
	{#if error}<p class="error" role="alert">{error}</p>{/if}
</section>

<style>
	h2 {
		margin-top: 2rem;
		font-size: 1.2rem;
	}
	ul {
		list-style: none;
		padding: 0;
		margin: 0 0 0.75rem;
	}
	li {
		display: flex;
		justify-content: space-between;
		gap: 1rem;
		padding: 0.35rem 0;
		border-bottom: 1px solid var(--line);
	}
	.over {
		color: var(--muted);
	}
	.made {
		margin: 0 0 1rem;
		padding: 0.75rem 1rem;
		background: var(--selected);
		border-radius: 0.5rem;
	}
	.made p {
		margin: 0 0 0.5rem;
	}
	.made input {
		flex: 1;
		min-width: 12rem;
	}
	form {
		display: flex;
		flex-direction: column;
		align-items: flex-start;
		gap: 0.75rem;
	}
	.row {
		display: flex;
		flex-wrap: wrap;
		gap: 0.5rem 1rem;
	}
	fieldset {
		display: flex;
		flex-wrap: wrap;
		gap: 0.25rem 1rem;
		margin: 0;
		border: 1px solid var(--line);
		border-radius: 0.5rem;
	}
	.check {
		display: inline-flex;
		align-items: center;
		gap: 0.4rem;
		padding: 0.35rem 0;
	}
	.chosen {
		width: 100%;
		max-width: 32rem;
	}
</style>
