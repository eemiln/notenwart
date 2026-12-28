<!-- SPDX-License-Identifier: AGPL-3.0-or-later -->
<script lang="ts">
	import { at, goto } from '#lib/router.svelte.js';
	import { api, message, type Ensemble, type WorkEntry } from '#lib/api/index.js';
	import { formatDuration } from '#lib/durations.js';
	import { isStaff } from '#lib/session.svelte.js';
	import { i18n, plural, t } from '#lib/i18n/index.svelte.js';
	import { confirm, notify } from '#lib/dialog.svelte.js';
	import DataTable, { type Column } from '#lib/components/DataTable.svelte';
	import Autocomplete from '#lib/components/Autocomplete.svelte';
	import Select from '#lib/components/Select.svelte';

	let works = $state<WorkEntry[]>([]);
	let tags = $state<string[]>([]);
	let composers = $state<string[]>([]);
	let ensembles = $state<Ensemble[]>([]);
	let tag = $state('');
	let loading = $state(true);
	let error = $state('');
	let selected = $state<string[]>([]);
	let giving = $state(false);
	let ensemble = $state('');
	let busy = $state(false);

	let title = $state('');
	let composer = $state('');

	const staff = $derived(isStaff());
	const empty = $derived(tag ? t('No works match.') : t('No works yet. Add the first one above.'));

	const columns = $derived<Column<WorkEntry>[]>([
		{ id: 'title', label: t('Title'), value: (w) => w.title },
		{ id: 'composer', label: t('Composer'), value: (w) => w.composer },
		{ id: 'arranger', label: t('Arranger'), value: (w) => w.arranger, wide: true },
		{ id: 'publisher', label: t('Publisher'), value: (w) => w.publisher, hidden: true, wide: true },
		{
			id: 'instrumentation',
			label: t('Instrumentation'),
			value: (w) => w.instrumentation,
			hidden: true,
			wide: true
		},
		{
			id: 'difficulty',
			label: t('Difficulty'),
			value: (w) => w.difficulty,
			hidden: true,
			align: 'right'
		},
		{
			id: 'duration',
			label: t('Duration'),
			value: (w) => w.duration_seconds,
			hidden: true,
			align: 'right'
		},
		{ id: 'tags', label: t('Tags'), value: (w) => w.tags.join(', '), wide: true },
		{ id: 'parts', label: t('Parts'), value: (w) => w.parts, align: 'right' },
		{ id: 'files', label: t('Files'), value: (w) => w.sources, align: 'right', hidden: true },
		{
			id: 'archive',
			label: t('Place in the archive'),
			value: (w) => w.archive_location,
			hidden: true,
			wide: true
		},
		{ id: 'updated', label: t('Changed'), value: (w) => w.updated_at, hidden: true, wide: true }
	]);

	async function load() {
		const { data, error: failure } = await api.GET('/notenwart/api/v1/works', {
			params: { query: { tag: tag || undefined } }
		});
		loading = false;
		if (data) {
			works = data;
			selected = selected.filter((id) => data.some((w) => w.id === id));
		} else error = message(failure);
	}

	$effect(() => {
		void tag;
		load();
	});

	$effect(() => {
		api.GET('/notenwart/api/v1/works/suggestions').then(({ data }) => {
			tags = [...(data?.tags ?? [])].sort((a, b) => a.localeCompare(b));
			composers = data?.composers ?? [];
		});
		if (staff) api.GET('/notenwart/api/v1/ensembles').then(({ data }) => (ensembles = data ?? []));
	});

	async function create(event: SubmitEvent) {
		event.preventDefault();
		busy = true;
		const { data, error: failure } = await api.POST('/notenwart/api/v1/works', {
			body: { title, composer: composer || null, tags: [] }
		});
		busy = false;
		if (data) await goto(at(`/works/${data.id}`));
		else error = message(failure);
	}

	async function give() {
		busy = true;
		const { error: failure } = await api.POST('/notenwart/api/v1/ensembles/{ensemble}/works', {
			params: { path: { ensemble } },
			body: { works: selected }
		});
		busy = false;
		if (failure) return notify(message(failure), 'error');
		notify(plural(selected.length, 'Done for {n} work.', 'Done for {n} works.'));
		giving = false;
		selected = [];
	}

	async function remove() {
		const ok = await confirm({
			title: plural(selected.length, 'Delete {n} work?', 'Delete {n} works?'),
			message: t('Their files and parts are deleted too. This cannot be undone.'),
			confirm: t('Delete'),
			danger: true
		});
		if (!ok) return;
		busy = true;
		let done = 0;
		for (const work of selected) {
			const { error: failure } = await api.DELETE('/notenwart/api/v1/works/{work}', {
				params: { path: { work } }
			});
			if (failure) notify(message(failure), 'error');
			else done++;
		}
		busy = false;
		if (done) notify(plural(done, 'Done for {n} work.', 'Done for {n} works.'));
		await load();
	}
</script>

<h1>{t('Library')}</h1>

{#if staff}
	<form class="create" onsubmit={create}>
		<input placeholder={t('Title of a new work')} bind:value={title} required maxlength="300" />
		<Autocomplete
			placeholder={t('Composer')}
			label={t('Composer')}
			bind:value={composer}
			suggestions={composers}
		/>
		<button class="primary" disabled={busy || !title.trim()}>{t('Add work')}</button>
		<a class="button" href={at('/works/import')}>{t('Import a folder')}</a>
		<a class="button" href={at('/loans')}>{t('Loans')}</a>
	</form>
{/if}

{#if error}<p class="error">{error}</p>{/if}

{#snippet tagFilter()}
	<Select
		bind:value={tag}
		label={t('Tag')}
		options={[
			{ value: '', label: t('All tags') },
			...tags.map((name) => ({ value: name, label: name }))
		]}
	/>
{/snippet}

{#snippet workCell(work: WorkEntry, column: Column<WorkEntry>)}
	{#if column.id === 'title'}
		<a href={at(`/works/${work.id}`)}><strong>{work.title}</strong></a>
	{:else if column.id === 'tags'}
		<span class="tags">
			{#each work.tags as name (name)}<span class="tag">{name}</span>{/each}
		</span>
	{:else if column.id === 'duration'}
		{formatDuration(work.duration_seconds)}
	{:else if column.id === 'updated'}
		<span class="muted">{new Date(work.updated_at).toLocaleDateString(i18n.locale)}</span>
	{:else}
		{column.value(work) ?? ''}
	{/if}
{/snippet}

{#if loading}
	<p class="muted">{t('Loading…')}</p>
{:else if staff}
	<DataTable
		id="works"
		rows={works}
		key={(w) => w.id}
		{columns}
		cell={workCell}
		actions={tagFilter}
		bind:selected
		{empty}
		filterPlaceholder={t('Filter by title, composer, tag …')}
	>
		{#snippet bulk()}
			{#if giving}
				<Select
					bind:value={ensemble}
					label={t('Ensemble')}
					placeholder={t('Ensemble …')}
					options={ensembles.map((e) => ({ value: e.id, label: e.name }))}
				/>
				<button class="primary" disabled={busy || !ensemble} onclick={give}>{t('Apply')}</button>
				<button onclick={() => (giving = false)}>{t('Cancel')}</button>
			{:else}
				<button onclick={() => (giving = true)}>{t('Give to ensemble …')}</button>
				<button class="danger" disabled={busy} onclick={remove}>{t('Delete')}</button>
			{/if}
		{/snippet}
	</DataTable>
{:else}
	<DataTable
		id="works"
		rows={works}
		key={(w) => w.id}
		{columns}
		cell={workCell}
		actions={tagFilter}
		{empty}
		filterPlaceholder={t('Filter by title, composer, tag …')}
	/>
{/if}

<style>
	.create {
		display: flex;
		flex-wrap: wrap;
		gap: 0.5rem;
		margin-bottom: 1rem;
	}
	.create input:first-child {
		flex: 1 1 16rem;
	}
	a {
		color: var(--text);
		text-decoration: none;
	}
	a:hover {
		text-decoration: underline;
	}
	.tags {
		display: inline-flex;
		flex-wrap: wrap;
		gap: 0.25rem;
	}
	.tag {
		font-size: 0.8em;
		background: var(--surface);
		border: 1px solid var(--line);
		border-radius: 999px;
		padding: 0.1rem 0.5rem;
	}
</style>
