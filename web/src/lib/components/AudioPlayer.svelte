<!-- SPDX-License-Identifier: AGPL-3.0-or-later -->
<!-- Plays the recordings of a work: slower or faster at the same pitch, and a passage from A to B again and again. -->
<script lang="ts">
	import { API, type Recording } from '#lib/api/index.js';
	import { formatDuration } from '#lib/durations.js';
	import { t } from '#lib/i18n/index.svelte.js';
	import { again, press, type Passage } from '#lib/recordings.js';
	import Icon from './Icon.svelte';

	interface Props {
		recordings: Recording[];
	}
	let { recordings }: Props = $props();

	const rates = [0.5, 0.6, 0.75, 0.9, 1, 1.1, 1.25];

	let chosen = $state('');
	let audio = $state<HTMLAudioElement>();
	let paused = $state(true);
	let time = $state(0);
	let duration = $state(0);
	let rate = $state(1);
	let passage = $state.raw<Passage>(null);
	let broken = $state(false);

	const recording = $derived(recordings.find(({ id }) => id === chosen) ?? recordings[0]);

	$effect(() => {
		void recording?.id;
		passage = null;
		broken = false;
	});

	// `timeupdate` comes four times a second: too seldom to end a passage in time.
	$effect(() => {
		if (paused || !passage) return;
		let frame = 0;
		const look = () => {
			const back = audio && again(passage, audio.currentTime);
			if (audio && back != null) audio.currentTime = back;
			frame = requestAnimationFrame(look);
		};
		look();
		return () => cancelAnimationFrame(frame);
	});

	function seek(to: number) {
		if (audio) audio.currentTime = Math.max(0, Math.min(to, duration || to));
	}

	function toggle() {
		if (!audio) return;
		if (audio.paused) audio.play().catch(() => (broken = true));
		else audio.pause();
	}
</script>

{#if recording}
	<div class="player" role="group" aria-label={t('Recordings')}>
		{#if recordings.length > 1}
			<select aria-label={t('Recording')} value={recording.id} onchange={(event) => (chosen = event.currentTarget.value)}>
				{#each recordings as { id, title } (id)}<option value={id}>{title}</option>{/each}
			</select>
		{:else}
			<strong>{recording.title}</strong>
		{/if}
		<button onclick={() => seek(time - 5)} title={t('5 seconds back')} aria-label={t('5 seconds back')}>−5</button>
		<button class="icon" onclick={toggle} title={paused ? t('Play') : t('Pause')}>
			<Icon name={paused ? 'play' : 'pause'} label={paused ? t('Play') : t('Pause')} />
		</button>
		<button onclick={() => seek(time + 5)} title={t('5 seconds ahead')} aria-label={t('5 seconds ahead')}>+5</button>
		<input
			type="range"
			min="0"
			max={duration || 0}
			step="0.1"
			value={time}
			oninput={(event) => seek(Number(event.currentTarget.value))}
			aria-label={t('Position')}
		/>
		<span class="time">{formatDuration(time)} / {formatDuration(duration)}</span>
		<select class="rate" bind:value={rate} aria-label={t('Speed')}>
			{#each rates as one (one)}<option value={one}>{one}×</option>{/each}
		</select>
		<button
			aria-pressed={passage !== null}
			onclick={() => {
				const at = audio?.currentTime ?? time;
				passage = press(passage, at);
				if (passage?.[1] !== undefined) seek(passage[0]);
			}}
			title={t('Repeat a passage: set start, then end; once more to stop.')}
		>
			{#if !passage}{t('A–B')}
			{:else if passage[1] === undefined}{t('A {time} – set B', { time: formatDuration(passage[0]) })}
			{:else}{formatDuration(passage[0])}–{formatDuration(passage[1])}{/if}
		</button>
		{#if broken}<span role="alert">{t('This browser does not play this file.')}</span>{/if}
		<audio
			bind:this={audio}
			bind:paused
			bind:currentTime={() => time, (now) => (time = now)}
			bind:duration
			bind:playbackRate={rate}
			src="{API}/recordings/{recording.id}/file"
			preload="metadata"
			onloadedmetadata={() => audio && (audio.playbackRate = rate)}
			onerror={() => (broken = true)}
		></audio>
	</div>
{/if}

<style>
	.player {
		display: flex;
		flex-wrap: wrap;
		align-items: center;
		gap: 0.4rem;
		width: 100%;
	}
	strong,
	select {
		width: auto;
		max-width: 14rem;
		overflow: hidden;
		text-overflow: ellipsis;
		white-space: nowrap;
	}
	select {
		min-height: 2.5rem;
	}
	.rate {
		width: 5rem;
	}
	input {
		flex: 1 1 8rem;
		min-width: 6rem;
		accent-color: var(--accent);
	}
	.time {
		font-variant-numeric: tabular-nums;
		font-size: 0.9em;
		white-space: nowrap;
	}
</style>
