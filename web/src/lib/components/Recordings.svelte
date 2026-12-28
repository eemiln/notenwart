<!-- SPDX-License-Identifier: AGPL-3.0-or-later -->
<!-- The recordings of a work, for whoever sees it in full: to listen to, add, rename and delete. -->
<script lang="ts">
	import { api, API, message, type Instrument, type Part, type Recording } from '#lib/api/index.js';
	import { confirm, notify } from '#lib/dialog.svelte.js';
	import { formatDuration } from '#lib/durations.js';
	import { t } from '#lib/i18n/index.svelte.js';
	import { instrumentOptions } from '#lib/instruments.js';
	import { AUDIO, lengthOf, titleOf } from '#lib/recordings.js';
	import { uploadRecording } from '#lib/upload.js';
	import AudioPlayer from './AudioPlayer.svelte';
	import Icon from './Icon.svelte';
	import Select from './Select.svelte';

	interface Props {
		work: string;
		parts: Part[];
		instruments: Instrument[];
	}
	let { work, parts, instruments }: Props = $props();

	let recordings = $state.raw<Recording[]>([]);
	let uploads = $state<{ name: string; progress: number; error: string }[]>([]);
	let kind = $state<'full' | 'practice'>('practice');
	let origin = $state<'recorded' | 'generated'>('recorded');
	let part = $state('');
	let instrument = $state('');
	let renaming = $state('');
	let title = $state('');

	$effect(() => void load(work));

	async function load(of = work) {
		const path = { work: of };
		const { data } = await api.GET('/notenwart/api/v1/works/{work}/recordings', { params: { path } });
		if (of === work) recordings = data ?? [];
	}

	async function add(files: File[]) {
		const about = {
			kind,
			origin,
			part: (kind === 'practice' && part) || null,
			instrument: (kind === 'practice' && !part && instrument) || null
		};
		for (const file of files) {
			uploads.push({ name: file.name, progress: 0, error: '' });
			const entry = uploads.at(-1);
			if (!entry) continue;
			try {
				const known = { ...about, title: titleOf(file.name), duration_seconds: await lengthOf(file) };
				await uploadRecording(work, file, known, (done) => (entry.progress = done));
				uploads = uploads.filter((one) => one !== entry);
			} catch (error) {
				entry.error = error instanceof Error ? error.message : String(error);
			}
		}
		await load();
	}

	async function rename(recording: Recording) {
		const { id, work: _, ...about } = recording;
		const { error } = await api.PATCH('/notenwart/api/v1/recordings/{recording}', {
			params: { path: { recording: id } },
			body: { ...about, title }
		});
		if (error) return notify(message(error), 'error');
		renaming = '';
		await load();
	}

	async function remove({ id, title: name }: Recording) {
		const sure = { title: t('Delete the recording “{name}”?', { name }), confirm: t('Delete'), danger: true };
		if (!(await confirm(sure))) return;
		const { error } = await api.DELETE('/notenwart/api/v1/recordings/{recording}', {
			params: { path: { recording: id } }
		});
		if (error) notify(message(error), 'error');
		await load();
	}

	function belongsTo(recording: Recording): string {
		if (recording.kind === 'full') return t('whole work');
		const of = parts.find(({ id }) => id === recording.part)?.label;
		return of ?? instruments.find(({ id }) => id === recording.instrument)?.name ?? t('practice');
	}
</script>

{#if recordings.length}
	<div class="card"><AudioPlayer {recordings} /></div>
	<ul>
		{#each recordings as recording (recording.id)}
			<li>
				{#if renaming === recording.id}
					<form
						onsubmit={(event) => {
							event.preventDefault();
							void rename(recording);
						}}
					>
						<input bind:value={title} maxlength="120" required aria-label={t('Title')} />
						<button class="primary">{t('Save')}</button>
						<button type="button" onclick={() => (renaming = '')}>{t('Cancel')}</button>
					</form>
				{:else}
					<span class="about">
						<strong>{recording.title}</strong>
						<span class="muted">
							{[
								belongsTo(recording),
								recording.origin === 'generated' ? t('generated') : t('recorded'),
								formatDuration(recording.duration_seconds)
							]
								.filter(Boolean)
								.join(' · ')}
						</span>
					</span>
					<a class="button icon" href="{API}/recordings/{recording.id}/file?download=true" title={t('Download')}
						><Icon name="download" label={t('Download')} /></a
					>
					<button
						class="icon"
						title={t('Rename')}
						onclick={() => ([renaming, title] = [recording.id, recording.title])}
						><Icon name="edit" label={t('Rename')} /></button
					>
					<button class="icon danger" title={t('Delete')} onclick={() => remove(recording)}
						><Icon name="trash" label={t('Delete')} /></button
					>
				{/if}
			</li>
		{/each}
	</ul>
{:else}
	<p class="muted">{t('No recordings yet.')}</p>
{/if}

<div class="add">
	<Select
		bind:value={kind}
		label={t('Kind')}
		options={[
			{ value: 'practice', label: t('Practice recording of a part') },
			{ value: 'full', label: t('Full recording of the work') }
		]}
	/>
	<Select
		bind:value={origin}
		label={t('Origin')}
		options={[
			{ value: 'recorded', label: t('recorded') },
			{ value: 'generated', label: t('generated (e.g. from MIDI)') }
		]}
	/>
	{#if kind === 'practice'}
		<Select
			bind:value={part}
			label={t('Part')}
			options={[
				{ value: '', label: t('— by instrument or voice —') },
				...parts.map(({ id, label }) => ({ value: id, label }))
			]}
		/>
		{#if !part}
			<Select
				bind:value={instrument}
				label={t('Instrument')}
				placeholder={t('Instrument or voice …')}
				options={instrumentOptions(instruments)}
			/>
		{/if}
	{/if}
	<label class="button">
		{t('Add audio files …')}
		<input
			type="file"
			accept={AUDIO}
			multiple
			onchange={(event) => {
				const input = event.currentTarget;
				void add([...(input.files ?? [])]).then(() => (input.value = ''));
			}}
		/>
	</label>
</div>
<p class="muted small">{t('MP3, M4A (also voice memos), WAV, FLAC, Ogg/Opus, WebM, AIFF – no videos.')}</p>
{#each uploads as entry, i (i)}
	<p class="upload">
		{entry.name}
		{#if entry.error}
			<span class="error">{entry.error}</span>
			<button onclick={() => (uploads = uploads.filter((one) => one !== entry))}>{t('Dismiss')}</button>
		{:else}
			<progress max="1" value={entry.progress} aria-label={entry.name}></progress>
		{/if}
	</p>
{/each}

<style>
	.card {
		background: var(--surface);
		border-radius: var(--radius);
		padding: 0.5rem 0.75rem;
	}
	ul {
		list-style: none;
		margin: 0.5rem 0;
		padding: 0;
	}
	li,
	form,
	.add,
	.upload {
		display: flex;
		flex-wrap: wrap;
		align-items: center;
		gap: 0.5rem;
	}
	li {
		padding: 0.4rem 0;
		border-bottom: 1px solid var(--line);
	}
	.about {
		flex: 1 1 10rem;
		min-width: 0;
		overflow-wrap: anywhere;
	}
	.about .muted {
		display: block;
		font-size: 0.85em;
	}
	.add {
		margin-top: 1rem;
	}
	.small {
		font-size: 0.85em;
	}
	label input {
		display: none;
	}
</style>
