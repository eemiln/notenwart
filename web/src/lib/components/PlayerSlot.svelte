<!-- SPDX-License-Identifier: AGPL-3.0-or-later -->
<!--
	The accompaniment player at the bottom of a part, which can be hidden. Hiding keeps the player mounted (so a
	recording that is playing carries on); it is mounted only once it has been shown, so a part that opens with the
	player hidden does not load a recording at all. A small button brings it back.
-->
<script lang="ts">
	import type { Recording } from '#lib/api/index.js';
	import { t } from '#lib/i18n/index.svelte.js';
	import { playerView, setPlayerShown } from '#lib/playerPreference.svelte.js';
	import AudioPlayer from './AudioPlayer.svelte';

	let { recordings }: { recordings: Recording[] } = $props();

	let mounted = $state(false);
	$effect(() => {
		if (playerView.shown) mounted = true;
	});
</script>

{#if recordings.length}
	{#if mounted}
		<div hidden={!playerView.shown}>
			<AudioPlayer {recordings} dark onhide={() => setPlayerShown(false)} />
		</div>
	{/if}
	{#if !playerView.shown}
		<button class="reveal" onclick={() => setPlayerShown(true)} aria-label={t('Show the player')}>
			♪ {t('Accompaniment')}
		</button>
	{/if}
{/if}

<style>
	.reveal {
		padding: 0.3rem 0.7rem;
		border-radius: var(--radius);
		border: 1px solid transparent;
		background: rgb(20 24 28 / 0.9);
		color: #fff;
	}
</style>
