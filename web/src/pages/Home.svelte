<!-- SPDX-License-Identifier: AGPL-3.0-or-later -->
<script lang="ts">
	import { api, message, type Ensemble } from '#lib/api/index.js';
	import { at } from '#lib/router.svelte.js';
	import { plural, t } from '#lib/i18n/index.svelte.js';
	import { isStaff, readsLibrary, roleNames, session } from '#lib/session.svelte.js';

	const library = $derived(session.status?.library);
	let ensembles = $state<Ensemble[] | null>(null);
	let error = $state('');

	$effect(() => {
		if (library) load();
	});

	async function load() {
		const { data, error: failure } = await api.GET('/notenwart/api/v1/ensembles');
		if (data) ensembles = data;
		else error = message(failure);
	}
</script>

{#if library}
	<h1>{library.name}</h1>
	<p class="muted">{t('Your role: {role}', { role: t(roleNames[library.role]) })}</p>
	<h2>{!isStaff() ? t('Your ensembles') : t('Ensembles')}</h2>
	{#if error}
		<p class="error">{error}</p>
	{:else if ensembles === null}
		<p class="muted">{t('Loading…')}</p>
	{:else}
		<ul>
			{#each ensembles as ensemble (ensemble.id)}
				<li>
					<a href={at(`/ensembles/${ensemble.id}`)}>{ensemble.name}</a>
					<span class="muted">{plural(ensemble.members, '{n} member', '{n} members')}</span>
				</li>
			{:else}
				<li class="muted">{t('No ensembles yet.')}</li>
			{/each}
		</ul>
	{/if}
	{#if readsLibrary()}
		<p><a class="button" href={at('/works')}>{t('To the library')}</a></p>
	{:else}
		<p class="muted">
			{t('This version is being rebuilt: you see what your ensembles play, but not your sheet music yet.')}
		</p>
	{/if}
{:else if session.status?.set_up}
	<h1>{t('Welcome, {name}', { name: session.status.account.name })}</h1>
	<p>{t('You are not in the library of your organisation. Ask one of its admins to add you.')}</p>
{:else}
	<h1>{t('Welcome')}</h1>
	<p>{t('Your organisation has no library yet. One of its administrators sets it up by signing in here.')}</p>
{/if}
