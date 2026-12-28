<!-- SPDX-License-Identifier: AGPL-3.0-or-later -->
<!-- How an ensemble appears: a logo (larger ensembles), or a symbol on a colour (two clicks for smaller ones). -->
<script lang="ts">
	import { API, api, message, type Ensemble } from '#lib/api/index.js';
	import { COLOURS, SYMBOLS, ensembleLogo } from '#lib/looks.js';
	import { t } from '#lib/i18n/index.svelte.js';
	import { notify } from '#lib/dialog.svelte.js';
	import PictureField from './PictureField.svelte';

	interface Props {
		ensemble: Ensemble;
		onchange: () => void;
	}

	let { ensemble, onchange }: Props = $props();

	async function choose(symbol: string | null | undefined, colour: string | null | undefined) {
		const { error } = await api.PUT('/notenwart/api/v1/ensembles/{ensemble}/look', {
			params: { path: { ensemble: ensemble.id } },
			body: { symbol, colour }
		});
		if (error) notify(message(error), 'error');
		onchange();
	}
</script>

<div class="look">
	<div>
		<p class="label">{t('Logo')}</p>
		<PictureField
			name={ensemble.name}
			url={ensembleLogo(ensemble)}
			symbol={ensemble.symbol}
			colour={ensemble.colour}
			path="{API}/ensembles/{ensemble.id}/logo"
			{onchange}
		/>
	</div>
	<div>
		<p class="label">{t('Or a symbol')}</p>
		<div class="symbols" role="group" aria-label={t('Symbol')}>
			<button
				class:on={!ensemble.symbol}
				onclick={() => choose(null, ensemble.colour)}
				aria-pressed={!ensemble.symbol}
				title={t('Initials')}>Aa</button
			>
			{#each SYMBOLS as symbol (symbol)}
				<button
					class:on={ensemble.symbol === symbol}
					aria-pressed={ensemble.symbol === symbol}
					onclick={() => choose(symbol, ensemble.colour)}>{symbol}</button
				>
			{/each}
		</div>
		<div class="colours" role="group" aria-label={t('Colour')}>
			{#each COLOURS as colour (colour)}
				<button
					class="swatch"
					class:on={ensemble.colour === colour}
					style:background={colour}
					aria-label={colour}
					aria-pressed={ensemble.colour === colour}
					onclick={() => choose(ensemble.symbol, colour)}
				></button>
			{/each}
		</div>
		{#if ensemble.logo}
			<p class="muted small">{t('The logo is shown while there is one.')}</p>
		{/if}
	</div>
</div>

<style>
	.look {
		display: flex;
		margin-top: 1.5rem;
		flex-wrap: wrap;
		gap: 1rem 2.5rem;
	}
	.label {
		margin: 0 0 0.4rem;
		font-size: 0.85em;
		color: var(--muted);
	}
	.symbols,
	.colours {
		display: flex;
		flex-wrap: wrap;
		gap: 0.3rem;
		max-width: 26rem;
	}
	.colours {
		margin-top: 0.5rem;
	}
	.symbols button {
		width: 2.3rem;
		height: 2.3rem;
		padding: 0;
		font-size: 1.15rem;
	}
	.swatch {
		width: 1.6rem;
		height: 1.6rem;
		padding: 0;
		border-radius: 50%;
	}
	button.on {
		outline: 2px solid var(--accent);
		outline-offset: 1px;
	}
	.small {
		font-size: 0.85em;
	}
</style>
