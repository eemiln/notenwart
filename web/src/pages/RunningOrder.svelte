<!-- SPDX-License-Identifier: AGPL-3.0-or-later -->
<!-- A concert's running order for printing: start times, works with composer and arranger, breaks, durations. -->
<script lang="ts">
	import { api, message, type Programme } from '#lib/api/index.js';
	import { formatDate } from '#lib/dates.js';
	import { formatDuration } from '#lib/durations.js';
	import { t } from '#lib/i18n/index.svelte.js';
	import { by } from '#lib/offline.svelte.js';
	import { clockAfter, timed } from '#lib/programmes.js';
	import { at, page } from '#lib/router.svelte.js';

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
	const order = $derived(programme && timed(programme));
</script>

{#if programme && order}
	{@const start = programme.start_time}
	<p class="no-print"><a href={at(`/ensembles/${programme.ensemble}`)}>← {ensemble}</a></p>
	<article class="sheet">
		<header>
			<p class="ensemble">{ensemble}</p>
			<h1>{programme.name}</h1>
			<p class="muted">
				{[programme.date && formatDate(programme.date), start && t('at {time}', { time: start }), programme.venue]
					.filter(Boolean)
					.join(' · ')}
			</p>
			<button class="primary no-print" onclick={() => window.print()}>{t('Print')}</button>
		</header>
		<table>
			<thead>
				<tr>
					<th>{t('No.')}</th>
					{#if start}<th>{t('Time')}</th>{/if}
					<th>{t('Work')}</th>
					<th class="right">{t('Duration')}</th>
				</tr>
			</thead>
			<tbody>
				{#each order.rows as row, i (i)}
					<tr class:break={!row.work}>
						<td>{row.number ?? ''}</td>
						{#if start}<td class="clock">{clockAfter(start, row.start)}</td>{/if}
						<td>
							<strong>{row.work?.title ?? row.label}</strong>
							{#if row.work && by(row.work)}<span class="by">{by(row.work)}</span>{/if}
							{#if row.note}<span class="note">{row.note}</span>{/if}
						</td>
						<td class="right">{formatDuration(row.duration_seconds) || '–'}</td>
					</tr>
				{/each}
			</tbody>
			<tfoot>
				<tr>
					<td colspan={start ? 3 : 2}>
						{t('Total')}
						{#if start}· {t('ends about {time}', { time: clockAfter(start, order.total) })}{/if}
					</td>
					<td class="right">{formatDuration(order.total)}</td>
				</tr>
			</tfoot>
		</table>
		{#if programme.notes}<p class="notes">{programme.notes}</p>{/if}
	</article>
{:else if error}
	<p class="error">{error}</p>
{:else}
	<p class="muted">{t('Loading…')}</p>
{/if}

<style>
	.sheet {
		max-width: 48rem;
	}
	.sheet header {
		margin-bottom: 1rem;
	}
	.ensemble {
		margin: 0;
		color: var(--muted);
		text-transform: uppercase;
		letter-spacing: 0.05em;
		font-size: 0.85em;
	}
	h1 {
		margin: 0.1rem 0;
	}
	table {
		width: 100%;
		border-collapse: collapse;
	}
	th,
	td {
		text-align: left;
		padding: 0.45rem 0.5rem;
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
		white-space: nowrap;
	}
	.clock {
		font-variant-numeric: tabular-nums;
		width: 4.5rem;
	}
	td:first-child,
	th:first-child {
		width: 2.5rem;
	}
	.by,
	.note {
		display: block;
		font-size: 0.9em;
		color: var(--muted);
	}
	.note {
		font-style: italic;
	}
	tr.break td {
		background: var(--surface);
	}
	tfoot td {
		font-weight: 600;
		border-bottom: none;
	}
	.notes {
		white-space: pre-line;
		color: var(--muted);
	}
	@media print {
		tr.break td {
			background: #eee;
		}
		.sheet {
			max-width: none;
		}
	}
</style>
