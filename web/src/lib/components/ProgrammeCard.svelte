<!-- SPDX-License-Identifier: AGPL-3.0-or-later -->
<!--
	A concert of an ensemble: works and breaks in their order with durations, the total and – with a start time – when each
	begins. Whoever looks after the ensemble drags them, or uses the arrows, and adds breaks and notes.
-->
<script lang="ts">
	import {
		api,
		message,
		type EnsembleDetail,
		type NewItem,
		type Programme,
		type ProgrammeItem
	} from '#lib/api/index.js';
	import { formatDate } from '#lib/dates.js';
	import { confirm, notify } from '#lib/dialog.svelte.js';
	import { formatDuration, parseDuration } from '#lib/durations.js';
	import { plural, t } from '#lib/i18n/index.svelte.js';
	import { by } from '#lib/offline.svelte.js';
	import { clockAfter, timed, unchanged } from '#lib/programmes.js';
	import { at } from '#lib/router.svelte.js';
	import { isStaff } from '#lib/session.svelte.js';
	import { workInput } from '#lib/works.js';
	import Icon from '#lib/components/Icon.svelte';
	import Select from '#lib/components/Select.svelte';

	interface Props {
		programme: Programme;
		detail: EnsembleDetail;
		/** Called after every change, to load the ensemble again. */
		onchange: () => Promise<unknown>;
	}

	let { programme, detail, onchange }: Props = $props();

	let editing = $state(false);
	let name = $state('');
	let date = $state('');
	let startTime = $state('');
	let venue = $state('');
	let notes = $state('');
	let adding = $state('');
	let breakLabel = $state('');
	let breakLength = $state('');
	let busy = $state(false);
	let dragged = $state<number | null>(null);
	let noteFor = $state<number | null>(null);
	let noteText = $state('');
	let durationFor = $state<string | null>(null);
	let durationText = $state('');

	const manages = $derived(detail.ensemble.manages);
	const path = $derived({ params: { path: { programme: programme.id } } });
	const available = $derived(detail.works.filter(({ id }) => !programme.items.some(({ work }) => work?.id === id)));
	const order = $derived(timed(programme));
	const missing = $derived(programme.items.filter((item) => item.work && item.duration_seconds == null).length);

	/** Sends the whole order; what was sent before it is answered first. */
	async function save(items: NewItem[]): Promise<boolean> {
		busy = true;
		const { error } = await api.PUT('/notenwart/api/v1/programmes/{programme}/items', { ...path, body: { items } });
		if (error) notify(message(error), 'error');
		await onchange();
		busy = false;
		return !error;
	}
	const now = () => programme.items.map(unchanged);

	function move(from: number, to: number) {
		const items = now();
		const [item] = items.splice(from, 1);
		if (busy || !item || from === to || to < 0 || to > items.length) return;
		items.splice(to, 0, item);
		void save(items);
	}

	async function addWork(event: SubmitEvent) {
		event.preventDefault();
		if (adding && (await save([...now(), { kind: 'work', work: adding }]))) adding = '';
	}

	async function addBreak(event: SubmitEvent) {
		event.preventDefault();
		const duration_seconds = parseDuration(breakLength);
		if (Number.isNaN(duration_seconds)) return wrongDuration();
		const pause: NewItem = { kind: 'break', label: breakLabel.trim() || t('Interval'), duration_seconds };
		if (await save([...now(), pause])) breakLabel = breakLength = '';
	}

	async function saveNote(event: SubmitEvent, index: number) {
		event.preventDefault();
		if (await save(now().map((item, i) => (i === index ? { ...item, note: noteText } : item)))) noteFor = null;
	}

	const wrongDuration = () => notify(t('Write the duration as minutes:seconds, e.g. 4:30.'), 'error');

	/** A work's duration is the work's own; it is set here because here it is missed. */
	async function saveDuration(event: SubmitEvent, work: string) {
		event.preventDefault();
		const duration_seconds = parseDuration(durationText);
		if (Number.isNaN(duration_seconds)) return wrongDuration();
		const of = { params: { path: { work } } };
		const { data, error } = await api.GET('/notenwart/api/v1/works/{work}', of);
		const changed = data && (await api.PUT('/notenwart/api/v1/works/{work}', { ...of, body: workInput(data.work, { duration_seconds }) }));
		const failure = error ?? changed?.error;
		if (failure) notify(message(failure), 'error');
		durationFor = null;
		await onchange();
	}

	function edit() {
		name = programme.name;
		date = programme.date ?? '';
		startTime = programme.start_time ?? '';
		venue = programme.venue ?? '';
		notes = programme.notes ?? '';
		editing = true;
	}

	async function saveDetails(event: SubmitEvent) {
		event.preventDefault();
		const { error } = await api.PUT('/notenwart/api/v1/programmes/{programme}', {
			...path,
			body: { name, date, start_time: startTime, venue, notes }
		});
		if (error) return notify(message(error), 'error');
		editing = false;
		await onchange();
	}

	async function remove() {
		const sure = await confirm({
			title: t('Delete the programme “{name}”? The works stay with the ensemble.', { name: programme.name }),
			confirm: t('Delete'),
			danger: true
		});
		if (!sure) return;
		const { error } = await api.DELETE('/notenwart/api/v1/programmes/{programme}', path);
		if (error) notify(message(error), 'error');
		await onchange();
	}

	const key = (item: ProgrammeItem, i: number) => item.work?.id ?? `break-${i}`;
</script>

<article class="programme">
	{#if editing && manages}
		<form class="details" onsubmit={saveDetails}>
			<label class="wide">{t('Name')} <input bind:value={name} required maxlength="120" /></label>
			<label>{t('Date')} <input type="date" bind:value={date} /></label>
			<label>{t('Starts at')} <input type="time" bind:value={startTime} /></label>
			<label class="wide">{t('Venue')} <input bind:value={venue} maxlength="200" /></label>
			<label class="full">{t('Notes')} <textarea rows="2" bind:value={notes}></textarea></label>
			<div class="full row">
				<button class="primary">{t('Save')}</button>
				<button type="button" onclick={() => (editing = false)}>{t('Cancel')}</button>
				<button type="button" class="danger" onclick={remove}>{t('Delete programme')}</button>
			</div>
		</form>
	{:else}
		<header>
			<h3>{programme.name}</h3>
			<span class="muted">
				{[
					programme.date && formatDate(programme.date),
					programme.start_time && t('at {time}', { time: programme.start_time }),
					programme.venue
				]
					.filter(Boolean)
					.join(' · ')}
			</span>
			<span class="spacer"></span>
			<a class="button" href={at(`/programmes/${programme.id}`)}>{t('Running order')}</a>
			<a class="button" href={at(`/programmes/${programme.id}/set-list`)}>{t('Set list')}</a>
			{#if manages}<button onclick={edit}>{t('Edit')}</button>{/if}
		</header>
		{#if programme.notes}<p class="notes">{programme.notes}</p>{/if}
	{/if}

	{#if programme.items.length === 0}
		<p class="muted">{t('No works in this programme yet.')}</p>
	{:else}
		<ol class="items">
			{#each order.rows as item, i (key(item, i))}
				<li
					class:break={!item.work}
					class:dragging={dragged === i}
					draggable={manages}
					ondragstart={() => (dragged = i)}
					ondragend={() => (dragged = null)}
					ondragover={(event) => event.preventDefault()}
					ondrop={(event) => {
						event.preventDefault();
						if (dragged !== null) move(dragged, i);
						dragged = null;
					}}
				>
					{#if manages}
						<span class="grip" aria-hidden="true"><Icon name="grip" size={16} /></span>
					{/if}
					{#if programme.start_time}
						<span class="clock">{clockAfter(programme.start_time, item.start)}</span>
					{/if}
					<span class="what">
						{#if item.work}
							<strong>{item.work.title}</strong>
							{#if by(item.work)}<span class="muted">{by(item.work)}</span>{/if}
						{:else}
							<em>{item.label}</em>
						{/if}
						{#if noteFor === i}
							<form class="row" onsubmit={(event) => saveNote(event, i)}>
								<input bind:value={noteText} maxlength="300" aria-label={t('Note')} />
								<button class="primary">{t('Save')}</button>
								<button type="button" onclick={() => (noteFor = null)}>{t('Cancel')}</button>
							</form>
						{:else if item.note}
							<span class="note">{item.note}</span>
						{/if}
					</span>
					<span class="duration">
						{#if item.work && durationFor === item.work.id}
							{@const work = item.work.id}
							<form class="row" onsubmit={(event) => saveDuration(event, work)}>
								<input class="short" bind:value={durationText} placeholder="4:30" aria-label={t('Duration')} />
								<button class="primary">{t('Save')}</button>
							</form>
						{:else if item.duration_seconds != null}
							{formatDuration(item.duration_seconds)}
						{:else if item.work && isStaff()}
							{@const work = item.work.id}
							<button
								class="link"
								onclick={() => {
									durationFor = work;
									durationText = '';
								}}>{t('Add duration')}</button
							>
						{:else}
							<span class="muted">–</span>
						{/if}
					</span>
					{#if manages}
						<span class="controls">
							<button
								class="icon"
								title={t('Note')}
								onclick={() => {
									noteFor = i;
									noteText = item.note ?? '';
								}}><Icon name="edit" size={16} label={t('Note')} /></button
							>
							<button class="icon" disabled={busy || i === 0} title={t('Move up')} onclick={() => move(i, i - 1)}
								><Icon name="chevronUp" size={16} label={t('Move up')} /></button
							>
							<button
								class="icon"
								disabled={busy || i === programme.items.length - 1}
								title={t('Move down')}
								onclick={() => move(i, i + 1)}><Icon name="chevronDown" size={16} label={t('Move down')} /></button
							>
							<button
								class="icon danger"
								disabled={busy}
								title={t('Remove')}
								onclick={() => save(now().filter((_, other) => other !== i))}
								><Icon name="x" size={16} label={t('Remove')} /></button
							>
						</span>
					{/if}
				</li>
			{/each}
		</ol>
		<p class="total">
			{t('Total {duration}', { duration: formatDuration(order.total) })}
			{#if programme.start_time}
				· {t('ends about {time}', { time: clockAfter(programme.start_time, order.total) })}
			{/if}
			{#if missing}
				· <span class="error">{plural(missing, '{n} work without duration', '{n} works without duration')}</span>
			{/if}
		</p>
	{/if}

	{#if manages}
		<div class="adders">
			{#if available.length}
				<form class="row" onsubmit={addWork}>
					<Select
						bind:value={adding}
						label={t('Work to add')}
						placeholder={t('Add a work of the ensemble …')}
						options={available.map(({ id, title, composer }) => ({
							value: id,
							label: title,
							hint: composer ?? undefined
						}))}
					/>
					<button disabled={!adding || busy}>{t('Add')}</button>
				</form>
			{/if}
			<form class="row" onsubmit={addBreak}>
				<input
					bind:value={breakLabel}
					maxlength="120"
					placeholder={t('Interval, speech …')}
					aria-label={t('Name of the break')}
				/>
				<input class="short" bind:value={breakLength} placeholder="15:00" aria-label={t('Duration')} />
				<button disabled={busy}>{t('Add break')}</button>
			</form>
		</div>
	{/if}
</article>

<style>
	.programme {
		border: 1px solid var(--line);
		border-radius: var(--radius);
		padding: 0.75rem 1rem;
		margin-bottom: 0.75rem;
	}
	header {
		display: flex;
		flex-wrap: wrap;
		align-items: center;
		gap: 0.5rem 0.75rem;
	}
	.spacer {
		flex: 1;
	}
	h3 {
		margin: 0;
		font-family: var(--serif);
		font-size: 1.05rem;
	}
	.notes {
		margin: 0.4rem 0 0;
		color: var(--muted);
		white-space: pre-line;
	}
	.details {
		display: grid;
		grid-template-columns: repeat(auto-fit, minmax(10rem, 1fr));
		gap: 0.6rem;
	}
	.details label {
		display: flex;
		flex-direction: column;
		gap: 0.2rem;
		font-size: 0.85em;
		color: var(--muted);
	}
	.details label > :global(*) {
		color: var(--text);
		font-size: 1rem;
	}
	.details .wide {
		grid-column: span 2;
	}
	.details .full {
		grid-column: 1 / -1;
	}
	.items {
		list-style: none;
		margin: 0.6rem 0 0;
		padding: 0;
		border-top: 1px solid var(--line);
	}
	.items li {
		display: flex;
		flex-wrap: wrap;
		align-items: baseline;
		gap: 0.6rem;
		padding: 0.4rem 0;
		border-bottom: 1px solid var(--line);
	}
	.items li[draggable='true'] {
		cursor: grab;
	}
	.items li.dragging {
		opacity: 0.4;
	}
	.items li.break {
		background: var(--surface);
	}
	.grip {
		color: var(--muted);
		align-self: center;
	}
	.clock {
		font-variant-numeric: tabular-nums;
		color: var(--muted);
		min-width: 3rem;
	}
	.what {
		flex: 1 1 10rem;
		display: flex;
		flex-wrap: wrap;
		gap: 0.15rem 0.6rem;
	}
	.note {
		flex-basis: 100%;
		font-size: 0.9em;
		color: var(--accent);
	}
	.duration {
		font-variant-numeric: tabular-nums;
		white-space: nowrap;
	}
	.controls {
		display: inline-flex;
		gap: 0.15rem;
	}
	.controls .icon {
		padding: 0.2rem;
	}
	.total {
		margin: 0.5rem 0 0;
		font-weight: 600;
	}
	.adders {
		display: flex;
		flex-wrap: wrap;
		gap: 0.5rem 1.5rem;
		margin-top: 0.6rem;
	}
	.row {
		display: flex;
		flex-wrap: wrap;
		gap: 0.5rem;
		align-items: center;
	}
	.short {
		width: 5rem;
	}
</style>
