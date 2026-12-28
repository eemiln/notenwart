<!-- SPDX-License-Identifier: AGPL-3.0-or-later -->
<!-- Choosing, replacing or removing a logo. -->
<script lang="ts">
	import { headers, message } from '#lib/api/index.js';
	import { notify } from '#lib/dialog.svelte.js';
	import { t } from '#lib/i18n/index.svelte.js';
	import { shrink } from '#lib/looks.js';
	import Look from './Look.svelte';

	interface Props {
		name: string;
		url: string | null;
		/** Where the picture is put and removed. */
		path: string;
		symbol?: string | null;
		colour?: string | null;
		onchange: () => void;
	}

	let { name, url, path, symbol = null, colour = null, onchange }: Props = $props();
	let busy = $state(false);

	async function send(method: string, body?: Blob) {
		const response = await fetch(path, { method, headers, body });
		if (response.ok) onchange();
		else notify(message(await response.json().catch(() => null)), 'error');
	}

	async function choose(event: Event) {
		const input = event.currentTarget as HTMLInputElement;
		const file = input.files?.[0];
		input.value = '';
		if (!file) return;
		busy = true;
		try {
			await send('PUT', await shrink(file, 512));
		} catch {
			notify(t('This picture cannot be read.'), 'error');
		}
		busy = false;
	}

	async function remove() {
		busy = true;
		await send('DELETE').catch(() => notify(t('The server does not answer.'), 'error'));
		busy = false;
	}
</script>

<div class="field">
	<Look {name} {url} {symbol} {colour} size={64} square />
	<label class="button" class:disabled={busy}>
		{url ? t('Replace …') : t('Choose a picture …')}
		<input type="file" accept="image/*" disabled={busy} onchange={choose} />
	</label>
	{#if url}<button class="link danger" disabled={busy} onclick={remove}>{t('Remove')}</button>{/if}
</div>

<style>
	.field {
		display: flex;
		align-items: center;
		gap: 0.75rem;
	}
	/* Out of sight, but there for the keyboard. */
	input {
		position: absolute;
		width: 1px;
		height: 1px;
		opacity: 0;
	}
	label:focus-within {
		outline: 2px solid var(--accent);
		outline-offset: 2px;
	}
	.disabled {
		opacity: 0.5;
	}
</style>
