<!-- SPDX-License-Identifier: AGPL-3.0-or-later -->
<!-- A page of an uploaded file to choose; the server draws it once it scrolls into view. -->
<script lang="ts">
	import { API } from '#lib/api/index.js';
	import { t } from '#lib/i18n/index.svelte.js';

	interface Props {
		source: string;
		number: number;
		selected: boolean;
		/** Position in the selection (1-based), shown on the page. */
		order: number | null;
		/** Labels of existing parts that contain this page. */
		used: string[];
		onclick: (event: MouseEvent) => void;
	}

	let { source, number, selected, order, used, onclick }: Props = $props();
	const picture = $derived(`${API}/sources/${source}/pages/${number}`);
	const name = $derived(t('Page {n}', { n: number }));
</script>

<div class="page" class:selected>
	<button type="button" aria-pressed={selected} {onclick} title={name}>
		<img src={picture} alt={name} loading="lazy" width="140" height="198" />
	</button>
	<a class="number" href="{picture}?large=true" target="_blank" rel="noopener" title={t('Show larger')}>
		{number}
	</a>
	{#if order}<span class="order">{order}</span>{/if}
	{#if used.length}<span class="used" title={used.join(', ')}>{used.join(', ')}</span>{/if}
</div>

<style>
	.page {
		position: relative;
		padding: 4px;
		background: var(--bg);
		border: 2px solid var(--line);
		border-radius: var(--radius);
		display: flex;
		flex-direction: column;
		align-items: center;
		gap: 4px;
	}
	.page.selected {
		border-color: var(--accent);
		background: var(--selected);
	}
	button {
		padding: 0;
		border: none;
		background: none;
	}
	img {
		width: 140px;
		height: 198px;
		object-fit: contain;
		background: #fff;
		display: block;
	}
	.number {
		font-size: 0.8em;
		color: var(--muted);
	}
	.order {
		position: absolute;
		top: 8px;
		right: 8px;
		background: var(--accent);
		color: var(--accent-text);
		border-radius: 999px;
		min-width: 1.6em;
		padding: 0 0.3em;
		font-weight: 700;
		text-align: center;
		pointer-events: none;
	}
	.used {
		max-width: 140px;
		font-size: 0.75em;
		color: var(--muted);
		overflow: hidden;
		text-overflow: ellipsis;
		white-space: nowrap;
	}
</style>
