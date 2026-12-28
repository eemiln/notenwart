<!-- SPDX-License-Identifier: AGPL-3.0-or-later -->
<script lang="ts">
	import type { EnsembleMember, Instrument, Plays } from '#lib/api/index.js';
	import { instrumentOptions } from '#lib/instruments.js';
	import { t } from '#lib/i18n/index.svelte.js';
	import { pictureOf } from '#lib/pictures.svelte.js';
	import Look from '#lib/components/Look.svelte';
	import Select from '#lib/components/Select.svelte';

	interface Props {
		member: EnsembleMember;
		instruments: Instrument[];
		/** May change who leads (admin and library). */
		staff: boolean;
		onsave: (leads: boolean, plays: Plays[]) => Promise<void>;
		onremove: () => void;
	}

	let { member, instruments, staff, onsave, onremove }: Props = $props();

	let instrument = $state('');
	let number = $state<number | null>(null);

	function label(part: Plays) {
		const name = instruments.find((i) => i.id === part.instrument)?.name ?? '?';
		return part.number
			? `${name} ${part.number}`
			: t('{instrument} (all parts)', { instrument: name });
	}

	async function add(event: SubmitEvent) {
		event.preventDefault();
		if (!instrument) return;
		await onsave(member.leads, [...member.plays, { instrument, number: number || null }]);
		instrument = '';
		number = null;
	}
</script>

<tr>
	<td>
		<span class="named"><Look name={member.name} url={pictureOf(member.account)} size={26} />{member.name}</span>
		{#if member.leads && !staff}<span class="badge">{t('Leader')}</span>{/if}
	</td>
	<td>
		{#if staff}
			<label class="leader">
				<input
					type="checkbox"
					checked={member.leads}
					onchange={(e) => onsave(e.currentTarget.checked, member.plays)}
				/>
				{t('Leads')}
			</label>
		{/if}
	</td>
	<td>
		<div class="plays">
			{#each member.plays as part, i (i)}
				<span class="chip">
					{label(part)}
					<button
						class="link"
						aria-label={t('Remove {item}', { item: label(part) })}
						onclick={() =>
							onsave(
								member.leads,
								member.plays.filter((_, j) => j !== i)
							)}>×</button
					>
				</span>
			{/each}
			<form onsubmit={add}>
				<Select
					bind:value={instrument}
					label={t('Instrument for {name}', { name: member.name })}
					placeholder={t('+ instrument')}
					options={instrumentOptions(instruments)}
				/>
				{#if instrument}
					<input
						type="number"
						min="1"
						max="99"
						placeholder={t('all')}
						bind:value={number}
						aria-label={t('Part number')}
					/>
					<button>{t('Add')}</button>
				{/if}
			</form>
		</div>
	</td>
	<td class="actions">
		{#if staff || !member.leads}
			<button class="danger" onclick={onremove}>{t('Remove')}</button>
		{/if}
	</td>
</tr>

<style>
	.named {
		display: inline-flex;
		align-items: center;
		gap: 0.5rem;
	}
	td {
		padding: 0.5rem 0.5rem 0.5rem 0;
		border-bottom: 1px solid var(--line);
		vertical-align: top;
	}
	.badge {
		font-size: 0.75rem;
		background: var(--selected);
		border-radius: 999px;
		padding: 0.1rem 0.5rem;
		margin-left: 0.5rem;
	}
	.leader {
		white-space: nowrap;
	}
	.plays {
		display: flex;
		flex-wrap: wrap;
		gap: 0.4rem;
		align-items: center;
	}
	.chip {
		background: var(--surface);
		border: 1px solid var(--line);
		border-radius: 999px;
		padding: 0.2rem 0.6rem;
		white-space: nowrap;
	}
	form {
		display: flex;
		gap: 0.4rem;
	}
	form input {
		width: 4.5rem;
	}
	.actions {
		text-align: right;
	}
	/* On a phone what they play has a line of its own. */
	@media (max-width: 600px) {
		tr {
			display: flex;
			flex-wrap: wrap;
			align-items: center;
			border-bottom: 1px solid var(--line);
		}
		td {
			border: none;
		}
		td:first-child {
			flex: 1 1 8rem;
		}
		td:nth-child(3) {
			order: 1;
			flex: 1 1 100%;
		}
	}
</style>
