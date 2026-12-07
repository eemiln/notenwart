<!-- SPDX-License-Identifier: AGPL-3.0-or-later -->
<!--
	Monitoring tokens (admins): a token lets a monitoring tool – a status page, a dashboard tile – read the counts of the
	organisation and nothing else. The token is shown once, when it is made.
-->
<script lang="ts">
	import { api, message, type MonitoringToken } from '#lib/api/index.js';
	import { i18n, t } from '#lib/i18n/index.svelte.js';
	import { confirm, notify } from '#lib/dialog.svelte.js';

	let tokens = $state<MonitoringToken[]>([]);
	let creating = $state(false);
	let name = $state('');
	let created = $state<MonitoringToken | null>(null);

	async function load() {
		const { data } = await api.GET('/monitoring-tokens');
		tokens = data ?? [];
	}

	$effect(() => {
		load();
	});

	function start() {
		creating = true;
		created = null;
		name = '';
	}

	async function create(event: SubmitEvent) {
		event.preventDefault();
		const { data, error } = await api.POST('/monitoring-tokens', { body: { name } });
		if (!data) return notify(message(error), 'error');
		created = data;
		creating = false;
		await load();
	}

	async function copy(token: string) {
		await navigator.clipboard.writeText(token);
		notify(t('Copied'));
	}

	async function revoke(token: MonitoringToken) {
		const ok = await confirm({
			title: t('Revoke the monitoring token for {name}?', { name: token.name }),
			message: t('The tool that uses it stops getting data at once.'),
			confirm: t('Revoke token'),
			danger: true
		});
		if (!ok) return;
		const { error } = await api.DELETE('/monitoring-tokens/{tokenId}', {
			params: { path: { tokenId: token.id } }
		});
		if (error) notify(message(error), 'error');
		await load();
	}

	const date = (iso: string) => new Date(iso).toLocaleDateString(i18n.locale);
</script>

<p class="muted">
	{t(
		'For a monitoring tool – a status page, a dashboard tile – that reads the counts of people, ensembles, works, parts and recordings and nothing else. It cannot sign in and sees no person. The tool sends the token in the header Authorization: Bearer … to /api/monitoring.'
	)}
</p>

{#if created?.token}
	<div class="created">
		<p><strong>{t('Monitoring token for {name}', { name: created.name })}</strong></p>
		<div class="row">
			<input readonly value={created.token} aria-label={t('Monitoring token')} />
			<button onclick={() => created?.token && copy(created.token)}>{t('Copy')}</button>
		</div>
		<p class="muted small">{t('It is shown only now. Lost it? Revoke it and make a new one.')}</p>
	</div>
{/if}

{#if tokens.length}
	<table class="tokens">
		<tbody>
			{#each tokens as token (token.id)}
				<tr class:off={token.revoked}>
					<td><strong>{token.name}</strong></td>
					<td class="muted">{t('made {date}', { date: date(token.createdAt) })}</td>
					<td class="muted">
						{token.revoked
							? t('revoked')
							: token.lastUsedAt
								? t('last used {date}', { date: date(token.lastUsedAt) })
								: t('not used yet')}
					</td>
					<td class="row-actions">
						{#if !token.revoked}
							<button class="link danger" onclick={() => revoke(token)}>{t('Revoke token')}</button>
						{/if}
					</td>
				</tr>
			{/each}
		</tbody>
	</table>
{/if}

{#if creating}
	<form class="new" onsubmit={create}>
		<label class="grow">
			{t('What it is for')}
			<input bind:value={name} required maxlength="120" placeholder={t('e.g. Homepage tile')} />
		</label>
		<div class="row">
			<button class="primary" disabled={!name.trim()}>{t('Make token')}</button>
			<button type="button" onclick={() => (creating = false)}>{t('Cancel')}</button>
		</div>
	</form>
{:else}
	<button onclick={start}>{t('New monitoring token …')}</button>
{/if}

<style>
	.created {
		background: var(--selected);
		border-radius: var(--radius);
		padding: 0.6rem 0.9rem;
		margin-bottom: 0.75rem;
	}
	.created p {
		margin: 0.2rem 0;
	}
	.created input {
		flex: 1;
		font-family: ui-monospace, monospace;
		font-size: 0.85em;
	}
	.tokens {
		width: 100%;
		border-collapse: collapse;
		margin-bottom: 0.75rem;
	}
	.tokens td {
		padding: 0.4rem 0.5rem 0.4rem 0;
		border-bottom: 1px solid var(--line);
	}
	.tokens tr.off td {
		color: var(--muted);
	}
	.new {
		display: flex;
		flex-direction: column;
		gap: 0.6rem;
		padding: 0.75rem;
		border: 1px solid var(--line);
		border-radius: var(--radius);
	}
	.row {
		display: flex;
		flex-wrap: wrap;
		align-items: end;
		gap: 0.5rem;
	}
	label {
		display: flex;
		flex-direction: column;
		gap: 0.2rem;
		font-size: 0.85em;
		color: var(--muted);
	}
	label > :global(*) {
		color: var(--text);
		font-size: 1rem;
	}
	.small {
		font-size: 0.85em;
	}
</style>
