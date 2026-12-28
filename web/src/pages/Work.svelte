<!-- SPDX-License-Identifier: AGPL-3.0-or-later -->
<script lang="ts">
	import { at, goto, page } from '#lib/router.svelte.js';
	import { api, API, message, type Instrument, type Part, type Recognition, type WorkDetail } from '#lib/api/index.js';
	import { formatDuration } from '#lib/durations.js';
	import { formatPages } from '#lib/pages.js';
	import { workInput } from '#lib/works.js';
	import { uploadSource } from '#lib/upload.js';
	import PaperArchive from '#lib/components/PaperArchive.svelte';
	import Recordings from '#lib/components/Recordings.svelte';
	import SourceSplitter from '#lib/components/SourceSplitter.svelte';
	import WorkForm from '#lib/components/WorkForm.svelte';
	import { isStaff } from '#lib/session.svelte.js';
	import { plural, t } from '#lib/i18n/index.svelte.js';
	import { confirm, notify } from '#lib/dialog.svelte.js';

	interface Upload {
		name: string;
		progress: number;
		error: string;
	}

	const id = $derived(page.params.id ?? '');
	let detail = $state<WorkDetail | null>(null);
	let instruments = $state<Instrument[]>([]);
	let error = $state('');
	let uploads = $state<Upload[]>([]);
	let dragging = $state(false);
	let showDetails = $state(false);
	let editing = $state<Part | null>(null);

	// What the first page of a file says about the work, offered field by field.
	type Detail = 'title' | 'composer' | 'arranger' | 'lyricist' | 'publisher';
	const details: Detail[] = ['title', 'composer', 'arranger', 'lyricist', 'publisher'];
	let found = $state<{ field: Detail; value: string; take: boolean }[] | null>(null);
	let reading = $state(false);
	const detailNames = $derived<Record<Detail, string>>({
		title: t('Title'),
		composer: t('Composer'),
		arranger: t('Arranger'),
		lyricist: t('Lyricist'),
		publisher: t('Publisher')
	});

	const work = $derived(detail?.work);
	const staff = $derived(isStaff());

	async function load() {
		const { data, error: failure } = await api.GET('/notenwart/api/v1/works/{work}', {
			params: { path: { work: id } }
		});
		if (data) detail = data;
		else error = message(failure);
	}

	$effect(() => {
		void id;
		load();
	});

	$effect(() => {
		api.GET('/notenwart/api/v1/instruments').then(({ data }) => (instruments = data ?? []));
	});

	async function readDetails(source: string, quiet = false) {
		reading = true;
		const { data, error: failure } = await api.GET('/notenwart/api/v1/sources/{source}/recognition', {
			params: { path: { source } }
		});
		reading = false;
		const current = work;
		if (!current) return;
		if (failure) return quiet ? undefined : notify(message(failure), 'error');
		const offers = details
			.map((field) => ({ field, value: (data as Recognition)[field] ?? '' }))
			.filter(({ field, value }) => value && value !== (current[field] ?? ''))
			// Empty fields are filled; what is there already only if someone ticks it.
			.map((offer) => ({ ...offer, take: !current[offer.field] }));
		if (offers.length) found = offers;
		else if (!quiet) notify(t('The first page says nothing new about this work.'));
	}

	async function takeDetails() {
		if (!work || !found) return;
		const changes = Object.fromEntries(found.filter((f) => f.take).map((f) => [f.field, f.value]));
		const { data, error: failure } = await api.PUT('/notenwart/api/v1/works/{work}', {
			params: { path: { work: id } },
			body: workInput(work, changes)
		});
		if (failure) return notify(message(failure), 'error');
		if (data && detail) detail.work = data;
		found = null;
		notify(t('Saved.'));
	}

	async function upload(files: FileList | File[]) {
		const chosen = [...files].filter(
			(f) => f.type === 'application/pdf' || f.name.toLowerCase().endsWith('.pdf')
		);
		if (chosen.length < files.length) notify(t('Only PDFs can be uploaded.'), 'error');
		// One after another: large scans would otherwise compete for the same connection.
		const first = uploads.length;
		uploads.push(...chosen.map((f) => ({ name: f.name, progress: 0, error: '' })));
		const entries = uploads.slice(first);
		for (const [i, entry] of entries.entries()) {
			const file = chosen[i];
			if (!file) continue;
			try {
				const source = await uploadSource(id, file, (progress) => (entry.progress = progress));
				uploads = uploads.filter((u) => u !== entry);
				// The first file of a work nothing is known about: see what its first page says.
				if (!found && work && !work.composer && !work.arranger && !work.publisher)
					readDetails(source.id, true);
			} catch (e) {
				entry.error = e instanceof Error ? e.message : String(e);
			}
			await load();
		}
	}

	function drop(event: DragEvent) {
		event.preventDefault();
		dragging = false;
		if (event.dataTransfer?.files.length) upload(event.dataTransfer.files);
	}

	async function deleteSource(source: string, name: string, parts: number) {
		const question = parts
			? plural(
					parts,
					'Delete “{name}” and its part? This cannot be undone.',
					'Delete “{name}” and its {n} parts? This cannot be undone.',
					{ name }
				)
			: t('Delete “{name}”? This cannot be undone.', { name });
		if (!(await confirm({ title: question, confirm: t('Delete'), danger: true }))) return;
		const { error: failure } = await api.DELETE('/notenwart/api/v1/sources/{source}', {
			params: { path: { source } }
		});
		if (failure) notify(message(failure), 'error');
		await load();
	}

	async function deletePart(part: Part) {
		const ok = await confirm({
			title: t('Delete the part “{name}”?', { name: part.label }),
			confirm: t('Delete'),
			danger: true
		});
		if (!ok) return;
		const { error: failure } = await api.DELETE('/notenwart/api/v1/parts/{part}', {
			params: { path: { part: part.id } }
		});
		if (failure) notify(message(failure), 'error');
		if (editing?.id === part.id) editing = null;
		await load();
	}

	async function deleteWork() {
		const ok = await confirm({
			title: t('Delete “{name}” with all files and parts? This cannot be undone.', { name: work?.title ?? '' }),
			confirm: t('Delete'),
			danger: true
		});
		if (!ok) return;
		const { error: failure } = await api.DELETE('/notenwart/api/v1/works/{work}', {
			params: { path: { work: id } }
		});
		if (failure) notify(message(failure), 'error');
		else await goto(at('/works'));
	}

	function instrumentName(id: string | null | undefined) {
		return instruments.find((i) => i.id === id)?.name ?? '—';
	}

	function sourceName(source: string) {
		return detail?.sources.find((s) => s.id === source)?.file_name ?? '';
	}
</script>

<p><a href={at('/works')}>← {t('Library')}</a></p>

{#if error}<p class="error">{error}</p>{/if}

{#if detail && work}
	<header class="title">
		<div>
			<h1>{work.title}</h1>
			<p class="muted">
				{[
					work.composer,
					work.arranger && t('arr. {name}', { name: work.arranger }),
					work.publisher,
					work.instrumentation,
					formatDuration(work.duration_seconds)
				]
					.filter(Boolean)
					.join(' · ') || t('No composer yet')}
			</p>
			{#if !staff && work.archive_location}
				<p class="muted">{t('Kept in: {place}', { place: work.archive_location })}</p>
			{/if}
		</div>
		{#if staff}
			<button onclick={() => (showDetails = !showDetails)} aria-expanded={showDetails}>
				{showDetails ? t('Hide details') : t('Edit details')}
			</button>
		{/if}
	</header>

	{#if showDetails && staff}
		<section class="card">
			{#key work.id}
				<WorkForm {work} onsaved={(saved) => detail && (detail.work = saved)} />
			{/key}
			<p><button class="danger" onclick={deleteWork}>{t('Delete work')}</button></p>
		</section>
	{/if}

	{#if found}
		<section class="card found">
			<p><strong>{t('Found on the first page')}</strong></p>
			{#each found as offer (offer.field)}
				<label>
					<input type="checkbox" bind:checked={offer.take} />
					<span class="field">{detailNames[offer.field]}</span>
					<span>{offer.value}</span>
					{#if work[offer.field]}
						<span class="muted"
							>{t('instead of “{value}”', { value: work[offer.field] ?? '' })}</span
						>
					{/if}
				</label>
			{/each}
			<p class="buttons">
				<button class="primary" disabled={!found.some((f) => f.take)} onclick={takeDetails}
					>{t('Take over')}</button
				>
				<button onclick={() => (found = null)}>{t('Discard')}</button>
			</p>
		</section>
	{/if}

	<section>
		<h2>{t('Parts')}</h2>
		{#if detail.parts.length === 0}
			<p class="muted">
				{staff
					? t('No parts yet. Upload a PDF, select its pages and create a part.')
					: t('No parts yet.')}
			</p>
		{:else}
			<table>
				<thead>
					<tr>
						<th>{t('Part')}</th><th>{t('Instrument')}</th><th>{t('Pages')}</th><th>{t('From')}</th>
						<th></th>
					</tr>
				</thead>
				<tbody>
					{#each detail.parts as part (part.id)}
						<tr class:editing={editing?.id === part.id}>
							<td>
								<a href={at(`/view/${part.id}`)}>{part.label}</a>
							</td>
							<td>{instrumentName(part.instrument)}</td>
							<td>{formatPages(part.pages)}</td>
							<td class="muted">
								{#if staff}
									{sourceName(part.source)}
								{:else}
									<a href="{API}/sources/{part.source}/file" target="_blank" rel="noopener">
										{sourceName(part.source)}
									</a>
								{/if}
							</td>
							<td class="row-actions">
								{#if staff}
									<button onclick={() => (editing = part)}>{t('Edit')}</button>
									<button class="danger" onclick={() => deletePart(part)}>{t('Delete')}</button>
								{/if}
							</td>
						</tr>
					{/each}
				</tbody>
			</table>
		{/if}
	</section>

	<section>
		<h2>{t('Recordings')}</h2>
		<Recordings work={id} parts={detail.parts} {instruments} />
	</section>

	{#if staff}
		<section>
			<h2>{t('Paper archive')}</h2>
			<PaperArchive work={id} place={work.archive_location} labels={detail.parts.map(({ label }) => label)} />
		</section>

		<section>
			<h2>{t('Files')}</h2>
			<label
				class="drop"
				class:dragging
				ondragover={(e) => {
					e.preventDefault();
					dragging = true;
				}}
				ondragleave={() => (dragging = false)}
				ondrop={drop}
			>
				<input
					type="file"
					accept="application/pdf,.pdf"
					multiple
					onchange={(e) => {
						const input = e.currentTarget;
						if (input.files?.length) upload(input.files).then(() => (input.value = ''));
					}}
				/>
				<strong>{t('Drop PDFs here')}</strong>
				{t('or click to choose. A score, single parts or a scan with everything – you split it below.')}
			</label>
			{#each uploads as entry, i (i)}
				<div class="upload">
					<span>{entry.name}</span>
					{#if entry.error}
						<span class="error">{entry.error}</span>
						<button onclick={() => (uploads = uploads.filter((u) => u !== entry))}>
							{t('Dismiss')}
						</button>
					{:else}
						<progress max="1" value={entry.progress} aria-label={entry.name}></progress>
					{/if}
				</div>
			{/each}

			{#each detail.sources as source (source.id)}
				{@const parts = detail.parts.filter((p) => p.source === source.id)}
				<div class="source-actions">
					<a href="{API}/sources/{source.id}/file" target="_blank" rel="noopener">
						{t('Open original')}
					</a>
					<button disabled={reading} onclick={() => readDetails(source.id)}>
						{reading ? t('Reading …') : t('Read details')}
					</button>
					<button
						class="danger"
						onclick={() => deleteSource(source.id, source.file_name, parts.length)}
					>
						{t('Delete file')}
					</button>
				</div>
				<SourceSplitter
					{source}
					work={id}
					{instruments}
					{parts}
					editing={editing?.source === source.id ? editing : null}
					onsaved={() => {
						editing = null;
						load();
					}}
					oncancel={() => (editing = null)}
				/>
			{/each}
		</section>
	{/if}
{:else if !error}
	<p class="muted">{t('Loading…')}</p>
{/if}

<style>
	.title {
		display: flex;
		flex-wrap: wrap;
		justify-content: space-between;
		align-items: start;
		gap: 1rem;
	}
	h1 {
		margin: 0;
	}
	h2 {
		margin-top: 2rem;
		font-size: 1.2rem;
	}
	.card {
		background: var(--surface);
		border-radius: var(--radius);
		padding: 1rem;
	}
	table {
		width: 100%;
		border-collapse: collapse;
	}
	th,
	td {
		text-align: left;
		padding: 0.5rem 0.5rem 0.5rem 0;
		border-bottom: 1px solid var(--line);
	}
	th {
		font-size: 0.85em;
		color: var(--muted);
		font-weight: 600;
	}
	tr.editing {
		background: var(--selected);
	}
	.row-actions {
		text-align: right;
		white-space: nowrap;
	}
	@media (max-width: 40rem) {
		thead,
		td:nth-child(4) {
			display: none;
		}
		td:nth-child(2),
		td:nth-child(3) {
			font-size: 0.85em;
		}
		.row-actions {
			white-space: normal;
		}
	}
	.drop {
		display: block;
		border: 2px dashed var(--line);
		border-radius: var(--radius);
		padding: 1.5rem;
		text-align: center;
		cursor: pointer;
		margin-bottom: 1rem;
	}
	.drop.dragging {
		border-color: var(--accent);
		background: var(--selected);
	}
	.drop input {
		display: none;
	}
	.upload {
		display: flex;
		flex-wrap: wrap;
		align-items: center;
		gap: 0.75rem;
		margin-bottom: 0.5rem;
	}
	.source-actions {
		display: flex;
		justify-content: flex-end;
		align-items: center;
		gap: 0.75rem;
		margin-bottom: 0.25rem;
	}
	.found {
		margin-top: 1rem;
	}
	.found p {
		margin: 0 0 0.5rem;
	}
	.found label {
		display: flex;
		flex-wrap: wrap;
		align-items: baseline;
		gap: 0.5rem;
		padding: 0.2rem 0;
	}
	.found .field {
		min-width: 7rem;
		color: var(--muted);
	}
	.found .buttons {
		display: flex;
		gap: 0.5rem;
		margin: 0.6rem 0 0;
	}
</style>
