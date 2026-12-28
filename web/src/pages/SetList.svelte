<!-- SPDX-License-Identifier: AGPL-3.0-or-later -->
<!--
	What a performing rights society asks for after a concert – in Germany the "Musikfolge" of the GEMA: the event, and of
	each work title, composer, lyricist, arranger, publisher, work number and duration. For printing and as CSV; it is not
	the society's own form.
-->
<script lang="ts">
	import { api, message, type Programme } from '#lib/api/index.js';
	import { toCsv } from '#lib/csv.js';
	import { formatDate } from '#lib/dates.js';
	import { download } from '#lib/download.js';
	import { plural, t } from '#lib/i18n/index.svelte.js';
	import { lacks, setList } from '#lib/programmes.js';
	import { at, page } from '#lib/router.svelte.js';
	import { readsLibrary, session } from '#lib/session.svelte.js';

	const id = $derived(page.params.id ?? '');
	let programme = $state.raw<Programme | null>(null);
	let ensemble = $state('');
	let error = $state('');

	$effect(() => {
		const wanted = id;
		void (async () => {
			const answer = await api
				.GET('/notenwart/api/v1/programmes/{programme}', { params: { path: { programme: wanted } } })
				.catch(() => null);
			if (!answer?.data) return (error = answer ? message(answer.error) : t('The server does not answer.'));
			const of = await api
				.GET('/notenwart/api/v1/ensembles/{ensemble}', { params: { path: { ensemble: answer.data.ensemble } } })
				.catch(() => null);
			ensemble = of?.data?.ensemble.name ?? '';
			programme = answer.data;
		})();
	});
	const rows = $derived(programme ? setList(programme) : []);
	const incomplete = $derived((programme?.items ?? []).filter(lacks).flatMap(({ work }) => (work ? [work] : [])));
	const organiser = $derived(session.status?.library?.name ?? '');
	const headings = $derived([
		t('No.'),
		t('Title'),
		t('Composer'),
		t('Lyricist'),
		t('Arranger'),
		t('Publisher'),
		t('Work number (GEMA)'),
		t('Duration')
	]);
	const facts = $derived([
		[t('Date'), programme?.date ? formatDate(programme.date) : ''],
		[t('Starts at'), programme?.start_time ?? ''],
		[t('Venue'), programme?.venue ?? ''],
		[t('Organiser'), organiser],
		[t('Ensemble'), ensemble]
	] as const);

	function save() {
		if (!programme) return;
		const event = [[t('Event'), programme.name], ...facts.map((fact) => [...fact]), []];
		const name = [t('set-list'), programme.date, programme.name].filter(Boolean).join('-').toLowerCase();
		const plain = name.replace(/[^\p{L}\p{N}]+/gu, '-').replace(/^-|-$/g, '');
		download(`${plain}.csv`, toCsv([...event, headings, ...rows]));
	}
</script>

{#if programme}
	<p class="no-print"><a href={at(`/ensembles/${programme.ensemble}`)}>← {ensemble}</a></p>
	<article>
		<header>
			<p class="kind">{t('Set list')}</p>
			<h1>{programme.name}</h1>
			<dl>
				{#each facts as [name, value] (name)}
					<dt>{name}</dt>
					<dd>{value || '–'}</dd>
				{/each}
			</dl>
			<div class="actions no-print">
				<button class="primary" onclick={() => window.print()}>{t('Print')}</button>
				<button onclick={save}>{t('Download as CSV')}</button>
			</div>
			<p class="muted no-print">
				{t(
					'For the performing rights society (e.g. GEMA): print it or transfer the details into its portal. This is not the society’s own form.'
				)}
			</p>
			{#if incomplete.length}
				<p class="warning no-print">
					{plural(
						incomplete.length,
						'{n} work lacks composer, duration or publisher:',
						'{n} works lack composer, duration or publisher:'
					)}
					{#each incomplete as work, i (work.id)}
						{i ? ', ' : ''}{#if readsLibrary()}<a href={at(`/works/${work.id}`)}>{work.title}</a
							>{:else}{work.title}{/if}
					{/each}
				</p>
			{/if}
		</header>
		<div class="scroll">
			<table>
				<thead>
					<tr>
						{#each headings as heading, i (i)}<th class:right={i === 7}>{heading}</th>{/each}
					</tr>
				</thead>
				<tbody>
					{#each rows as row, n (n)}
						<tr>
							{#each row as cell, i (i)}<td class:right={i === 7}>{cell}</td>{/each}
						</tr>
					{:else}
						<tr><td colspan="8" class="muted">{t('No works in this programme yet.')}</td></tr>
					{/each}
				</tbody>
			</table>
		</div>
	</article>
{:else if error}
	<p class="error">{error}</p>
{:else}
	<p class="muted">{t('Loading…')}</p>
{/if}

<style>
	.kind {
		margin: 0;
		color: var(--muted);
		text-transform: uppercase;
		letter-spacing: 0.05em;
		font-size: 0.85em;
	}
	h1 {
		margin: 0.1rem 0 0.75rem;
	}
	dl {
		display: grid;
		grid-template-columns: max-content 1fr;
		gap: 0.2rem 1rem;
		margin: 0 0 1rem;
	}
	dt {
		color: var(--muted);
	}
	dd {
		margin: 0;
	}
	.actions {
		display: flex;
		gap: 0.5rem;
		margin-bottom: 0.5rem;
	}
	.warning {
		background: var(--danger-bg);
		padding: 0.5rem 0.75rem;
		border-radius: var(--radius);
	}
	table {
		width: 100%;
		border-collapse: collapse;
		font-size: 0.95em;
	}
	th,
	td {
		text-align: left;
		padding: 0.4rem 0.45rem;
		border-bottom: 1px solid var(--line);
		vertical-align: top;
	}
	th {
		font-size: 0.8em;
		color: var(--muted);
	}
	.right {
		text-align: right;
		font-variant-numeric: tabular-nums;
	}
	.scroll {
		overflow-x: auto;
	}
	@media print {
		table {
			font-size: 0.85em;
		}
	}
</style>
