<!-- SPDX-License-Identifier: AGPL-3.0-or-later -->
<!-- Parts granted to one member besides those they play. -->
<script lang="ts">
	import { api, message, type EnsembleDetail, type Grant, type Part } from '#lib/api/index.js';
	import { t } from '#lib/i18n/index.svelte.js';
	import Select from '#lib/components/Select.svelte';

	let { detail }: { detail: EnsembleDetail } = $props();

	const ensemble = $derived(detail.ensemble.id);
	let grants = $state<Grant[]>([]);
	let account = $state('');
	let work = $state('');
	let part = $state('');
	let parts = $state<Part[]>([]);
	let error = $state('');

	async function load() {
		const { data, error: failure } = await api.GET('/notenwart/api/v1/ensembles/{ensemble}/grants', {
			params: { path: { ensemble } }
		});
		if (data) grants = data;
		else error = message(failure);
	}

	// Members and works that went took their grants with them.
	$effect(() => {
		void detail;
		load();
	});

	async function chooseWork(chosen: string) {
		part = '';
		parts = [];
		const { data, error: failure } = await api.GET('/notenwart/api/v1/works/{work}', {
			params: { path: { work: chosen } }
		});
		// Another may have been chosen meanwhile.
		if (work !== chosen) return;
		if (data) parts = data.parts;
		else error = message(failure);
	}

	async function grant(event: SubmitEvent) {
		event.preventDefault();
		error = '';
		const { error: failure } = await api.PUT('/notenwart/api/v1/ensembles/{ensemble}/grants/{account}/{part}', {
			params: { path: { ensemble, account, part } }
		});
		if (failure) error = message(failure);
		else part = '';
		await load();
	}

	async function takeBack(granted: Grant) {
		error = '';
		const { error: failure } = await api.DELETE('/notenwart/api/v1/ensembles/{ensemble}/grants/{account}/{part}', {
			params: { path: { ensemble, account: granted.account, part: granted.part } }
		});
		if (failure) error = message(failure);
		await load();
	}
</script>

<section>
	<h2>{t('Single parts')}</h2>
	<p class="muted">
		{t('Give one member one more part – the full score to who accompanies, or a second part to practise.')}
	</p>
	{#if grants.length}
		<ul>
			{#each grants as granted (granted.part + granted.account)}
				<li>
					<span><strong>{granted.name}</strong> – {granted.title}: {granted.label}</span>
					<button class="link danger" onclick={() => takeBack(granted)}>{t('Take back')}</button>
				</li>
			{/each}
		</ul>
	{/if}
	{#if detail.works.length && detail.members.length}
		<form onsubmit={grant}>
			<Select
				bind:value={account}
				label={t('Person')}
				placeholder={t('Person …')}
				options={detail.members.map((m) => ({ value: m.account, label: m.name }))}
			/>
			<Select
				bind:value={work}
				label={t('Work')}
				placeholder={t('Work …')}
				options={detail.works.map((w) => ({ value: w.id, label: w.title, hint: w.composer ?? undefined }))}
				onchange={chooseWork}
			/>
			<Select
				bind:value={part}
				label={t('Part')}
				placeholder={t('Part …')}
				disabled={!parts.length}
				options={parts.map((p) => ({ value: p.id, label: p.label }))}
			/>
			<button disabled={!account || !part}>{t('Give')}</button>
		</form>
	{:else}
		<p class="muted">{t('Give the ensemble members and works first.')}</p>
	{/if}
	{#if error}<p class="error">{error}</p>{/if}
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
	form {
		display: flex;
		flex-wrap: wrap;
		gap: 0.5rem;
	}
</style>
