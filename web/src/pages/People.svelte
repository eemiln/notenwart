<!-- SPDX-License-Identifier: AGPL-3.0-or-later -->
<script lang="ts">
	import { api, message, type PasswordLink, type Person, type Role } from '#lib/api/index.js';
	import { roleNames, session } from '#lib/session.svelte.js';
	import { i18n, t } from '#lib/i18n/index.svelte.js';
	import { confirm, notify } from '#lib/dialog.svelte.js';
	import DataTable, { type Column } from '#lib/components/DataTable.svelte';
	import Icon from '#lib/components/Icon.svelte';
	import ImportPeople from '#lib/components/ImportPeople.svelte';
	import Select from '#lib/components/Select.svelte';

	let people = $state<Person[]>([]);
	let error = $state('');
	let given = $state<{ name: string; link: PasswordLink } | null>(null);

	let name = $state('');
	let address = $state('');
	let role = $state<Role>('member');
	let busy = $state(false);

	const admin = $derived(session.status?.library?.role === 'admin');
	const makes = $derived(session.status?.may_make_accounts ?? false);
	const roles = Object.keys(roleNames) as Role[];
	const roleOptions = $derived(roles.map((r) => ({ value: r, label: t(roleNames[r]) })));

	const columns = $derived<Column<Person>[]>([
		{ id: 'name', label: t('Name'), value: (p) => p.name },
		{ id: 'address', label: t('Email'), value: (p) => p.address, wide: true },
		{ id: 'role', label: t('Role'), value: (p) => t(roleNames[p.role]) },
		{ id: 'ensembles', label: t('Ensembles'), value: (p) => p.ensembles.join(', '), wide: true },
		{ id: 'actions', label: '', value: () => '', sortable: false, align: 'right' }
	]);

	$effect(() => {
		load();
	});

	async function load() {
		const { data, error: failure } = await api.GET('/notenwart/api/v1/people');
		if (data) people = data;
		else error = message(failure);
	}

	async function add(event: SubmitEvent) {
		event.preventDefault();
		busy = true;
		error = '';
		const { data, error: failure } = await api.POST('/notenwart/api/v1/people', {
			body: { name, address, role }
		});
		busy = false;
		if (!data) {
			error = message(failure);
			return;
		}
		if (data.link) given = { name, link: data.link };
		else notify(t('Added. They sign in as before.'));
		name = address = '';
		role = 'member';
		await load();
	}

	function of(person: Person) {
		return { params: { path: { account: person.account } } };
	}

	async function changeRole(person: Person, role: Role) {
		const { error: failure } = await api.PATCH('/notenwart/api/v1/people/{account}', {
			...of(person),
			body: { role }
		});
		if (failure) notify(message(failure), 'error');
		else notify(t('Saved.'));
		await load();
	}

	async function makeLink(person: Person) {
		const { data, error: failure } = await api.POST(
			'/notenwart/api/v1/people/{account}/link',
			of(person)
		);
		if (data) given = { name: person.name, link: data };
		else notify(message(failure), 'error');
	}

	async function remove(person: Person) {
		const ok = await confirm({
			title: t('Remove {name} from the library?', { name: person.name }),
			message: t('They leave all ensembles here. Their account stays with the organisation.'),
			confirm: t('Remove'),
			danger: true
		});
		if (!ok) return;
		const { error: failure } = await api.DELETE('/notenwart/api/v1/people/{account}', of(person));
		if (failure) notify(message(failure), 'error');
		await load();
	}

	async function copy() {
		if (!given) return;
		await navigator.clipboard.writeText(given.link.url);
		notify(t('Copied'));
	}
</script>

<h1>{t('People')}</h1>

{#if admin}
	<form class="add" onsubmit={add}>
		<input placeholder={t('Name')} aria-label={t('Name')} bind:value={name} required maxlength="120" />
		<input type="email" placeholder={t('Email')} aria-label={t('Email')} bind:value={address} required />
		<Select bind:value={role} label={t('Role')} options={roleOptions} />
		<button class="primary" disabled={busy}>{t('Add')}</button>
	</form>
	{#if !makes}
		<p class="muted">
			{t(
				'You can add people who have an account. New accounts are made by whoever manages the accounts of the organisation.'
			)}
		</p>
	{/if}
{/if}

{#if given}
	<div class="given">
		<p>
			{t('{name} chooses a password with this link. Give it to them only: whoever has it has the account.', {
				name: given.name
			})}
		</p>
		<div class="link">
			<input readonly value={given.link.url} aria-label={t('Link to choose a password')} />
			<button onclick={copy}>{t('Copy')}</button>
		</div>
		<p class="muted">
			{t('Works once, until {date}.', {
				date: new Date(given.link.expires_at).toLocaleString(i18n.locale)
			})}
			<button class="link" onclick={() => (given = null)}>{t('Close')}</button>
		</p>
	</div>
{/if}

{#if error}<p class="error">{error}</p>{/if}

<DataTable
	id="people"
	rows={people}
	key={(p) => p.account}
	{columns}
	empty={t('No people yet.')}
	filterPlaceholder={t('Filter by name, email, ensemble …')}
>
	{#snippet cell(person, column)}
		{#if column.id === 'name'}
			{person.name}
			{#if !person.active}<span class="muted">({t('deactivated')})</span>{/if}
		{:else if column.id === 'role' && admin}
			<Select
				value={person.role}
				disabled={person.account === session.status?.account.id}
				label={t('Role of {name}', { name: person.name })}
				options={roleOptions}
				onchange={(value) => changeRole(person, value as Role)}
			/>
		{:else if column.id === 'actions'}
			{#if admin && person.account !== session.status?.account.id}
				<span class="row-actions">
					{#if makes}
						<button
							class="icon"
							title={t('New link to choose a password')}
							onclick={() => makeLink(person)}
						>
							<Icon name="link" label={t('New link to choose a password')} />
						</button>
					{/if}
					<button class="icon danger" title={t('Remove')} onclick={() => remove(person)}>
						<Icon name="trash" label={t('Remove')} />
					</button>
				</span>
			{/if}
		{:else}
			{column.value(person) ?? ''}
		{/if}
	{/snippet}
</DataTable>

{#if admin}<ImportPeople onimported={load} />{/if}

<style>
	.add {
		display: flex;
		flex-wrap: wrap;
		gap: 0.5rem;
		margin-bottom: 1rem;
	}
	.add input {
		flex: 1 1 12rem;
	}
	.given {
		background: var(--selected);
		border-radius: var(--radius);
		padding: 0.75rem 1rem;
		margin-bottom: 1rem;
	}
	.given p {
		margin: 0.25rem 0;
	}
	div.link {
		display: flex;
		gap: 0.5rem;
	}
	.link input {
		flex: 1;
		font-family: ui-monospace, monospace;
		font-size: 0.85em;
	}
	.row-actions {
		display: inline-flex;
		gap: 0.4rem;
		white-space: nowrap;
	}
</style>
