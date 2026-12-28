<!-- SPDX-License-Identifier: AGPL-3.0-or-later -->
<!-- What one writes with on a part, and for whom. -->
<script lang="ts">
	import type { Layer } from '#lib/api/index.js';
	import { t } from '#lib/i18n/index.svelte.js';
	import { pens, type Tool } from '#lib/strokes.js';
	import Icon from './Icon.svelte';

	interface Props {
		tool: Tool;
		/** The ensemble one writes for; null for oneself. */
		target: string | null;
		/** Those one may write for others on. */
		editable: Layer[];
		position: string;
		waiting: boolean;
		onundo?: () => void;
		onturn: (way: 'next' | 'prev') => void;
		ondone: () => void;
	}
	let { tool = $bindable(), target = $bindable(), editable, position, waiting, onundo, onturn, ondone }: Props = $props();

	const inks: Record<string, string> = $derived({
		'#1d2b45': t('Dark pen'),
		'#c62828': t('Red pen'),
		'#1565c0': t('Blue pen'),
		'#f2c200': t('Highlighter')
	});
</script>

<div class="tools" role="toolbar" aria-label={t('Annotation tools')}>
	{#each pens as pen (pen.colour)}
		<button
			class="pen {pen.tool}"
			aria-pressed={tool !== 'eraser' && tool.colour === pen.colour}
			aria-label={inks[pen.colour]}
			title={inks[pen.colour]}
			onclick={() => (tool = pen)}><span style:background={pen.colour}></span></button
		>
	{/each}
	<button aria-pressed={tool === 'eraser'} onclick={() => (tool = 'eraser')}>{t('Eraser')}</button>
	<button onclick={onundo} disabled={!onundo}>{t('Undo')}</button>
	{#if editable.length}
		<select
			aria-label={t('Write for')}
			value={target ?? ''}
			onchange={(event) => (target = event.currentTarget.value || null)}
		>
			<option value="">{t('For me')}</option>
			{#each editable as { ensemble, name } (ensemble)}
				<option value={ensemble}>{t('For everyone in {ensemble}', { ensemble: name ?? '' })}</option>
			{/each}
		</select>
	{/if}
	<span class="turn">
		<button onclick={() => onturn('prev')} title={t('Back')}><Icon name="chevronLeft" label={t('Back')} /></button>
		{position}
		<button onclick={() => onturn('next')} title={t('Next')}><Icon name="chevronRight" label={t('Next')} /></button>
	</span>
	{#if waiting}<span class="waiting">{t('Not at the server yet')}</span>{/if}
	<button class="done" onclick={ondone}>{t('Done')}</button>
</div>

<style>
	.tools {
		display: flex;
		flex-wrap: wrap;
		align-items: center;
		gap: 0.4rem;
		width: 100%;
	}
	.pen span {
		display: block;
		width: 1.1rem;
		height: 1.1rem;
		border-radius: 50%;
		border: 2px solid rgb(255 255 255 / 0.7);
	}
	.highlighter span {
		border-radius: 3px;
		width: 1.4rem;
	}
	select {
		width: auto;
		max-width: 14rem;
		min-height: 2.5rem;
		background: #3a404a;
		border-color: rgb(255 255 255 / 0.2);
		color: #fff;
	}
	.turn {
		display: inline-flex;
		align-items: center;
		gap: 0.4rem;
		font-variant-numeric: tabular-nums;
	}
	.waiting {
		font-size: 0.85em;
		opacity: 0.8;
	}
	.done {
		margin-left: auto;
	}
</style>
