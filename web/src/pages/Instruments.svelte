<!-- SPDX-License-Identifier: AGPL-3.0-or-later -->
<script lang="ts">
	import { api, message, type Instrument } from '#lib/api/index.js';
	import { t } from '#lib/i18n/index.svelte.js';
	import DataTable, { type Column } from '#lib/components/DataTable.svelte';

	let instruments = $state<Instrument[]>([]);
	let error = $state('');

	const columns = $derived<Column<Instrument>[]>([
		{ id: 'name', label: t('Name'), value: (i) => i.name },
		{ id: 'family', label: t('Family'), value: (i) => i.family },
		{ id: 'transposition', label: t('Sounds in'), value: (i) => i.transposition ?? 'C' },
		{ id: 'aliases', label: t('Also called'), value: (i) => i.aliases.join(', '), wide: true }
	]);

	$effect(() => {
		load();
	});

	async function load() {
		const { data, error: failure } = await api.GET('/notenwart/api/v1/instruments');
		if (data) instruments = data;
		else error = message(failure);
	}
</script>

<h1>{t('Instruments')}</h1>
{#if error}<p class="error">{error}</p>{/if}
<DataTable
	id="instruments"
	rows={instruments}
	key={(i) => i.id}
	{columns}
	filterPlaceholder={t('Filter …')}
/>
