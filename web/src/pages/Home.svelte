<!-- SPDX-License-Identifier: AGPL-3.0-or-later -->
<!-- The music of whoever is signed in: their ensembles with the parts they play from. -->
<script lang="ts">
	import { api, API, message, type Ensemble, type MyEnsemble } from '#lib/api/index.js';
	import Icon from '#lib/components/Icon.svelte';
	import { at } from '#lib/router.svelte.js';
	import { plural, t } from '#lib/i18n/index.svelte.js';
	import { isStaff, readsLibrary, roleNames, session } from '#lib/session.svelte.js';

	const library = $derived(session.status?.library);
	let music = $state<MyEnsemble[] | null>(null);
	let others = $state<Ensemble[]>([]);
	let error = $state('');

	$effect(() => {
		if (library) load(isStaff());
	});

	async function load(staff: boolean) {
		const { data, error: failure } = await api.GET('/notenwart/api/v1/music');
		if (!data) return (error = message(failure));
		music = data;
		if (!staff) return;
		const all = await api.GET('/notenwart/api/v1/ensembles');
		others = (all.data ?? []).filter((one) => !data.some((mine) => mine.ensemble.id === one.id));
	}

	function by(work: MyEnsemble['works'][number]) {
		return [work.composer, work.arranger && t('arr. {name}', { name: work.arranger })].filter(Boolean).join(' · ');
	}
</script>

{#if library}
	<h1>{t('My music')}</h1>
	<p class="muted">{library.name} · {t(roleNames[library.role])}</p>
	{#if error}
		<p class="error">{error}</p>
	{:else if music === null}
		<p class="muted">{t('Loading…')}</p>
	{:else}
		{#each music as { ensemble, works } (ensemble.id)}
			<section>
				<h2><a href={at(`/ensembles/${ensemble.id}`)}>{ensemble.name}</a></h2>
				{#each works as work (work.id)}
					<article>
						<h3>
							{work.title}
							{#if by(work)}<span class="muted">{by(work)}</span>{/if}
						</h3>
						<ul class="parts">
							{#each work.parts as part (part.id)}
								<li>
									<a href="{API}/parts/{part.id}/file" target="_blank" rel="noopener">
										{part.label}
										<span class="muted">{plural(part.pages, '{n} page', '{n} pages')}</span>
									</a>
									<a
										class="save"
										href="{API}/parts/{part.id}/file?download=true"
										aria-label={t('Download {name}', { name: `${work.title} – ${part.label}` })}
									>
										<Icon name="download" />
									</a>
								</li>
							{/each}
						</ul>
					</article>
				{:else}
					<p class="muted">
						{ensemble.works
							? t('None of its works has a part for you yet. Who leads the ensemble says what you play.')
							: t('No works yet.')}
					</p>
				{/each}
			</section>
		{:else}
			<p class="muted">{t('You are not in an ensemble yet.')}</p>
		{/each}
		{#if others.length}
			<h2>{music.length ? t('Other ensembles') : t('Ensembles')}</h2>
			<ul>
				{#each others as ensemble (ensemble.id)}
					<li>
						<a href={at(`/ensembles/${ensemble.id}`)}>{ensemble.name}</a>
						<span class="muted">{plural(ensemble.members, '{n} member', '{n} members')}</span>
					</li>
				{/each}
			</ul>
		{/if}
	{/if}
	{#if readsLibrary()}
		<p><a class="button" href={at('/works')}>{t('To the library')}</a></p>
	{/if}
{:else if session.status?.set_up}
	<h1>{t('Welcome, {name}', { name: session.status.account.name })}</h1>
	<p>{t('You are not in the library of your organisation. Ask one of its admins to add you.')}</p>
{:else}
	<h1>{t('Welcome')}</h1>
	<p>{t('Your organisation has no library yet. One of its administrators sets it up by signing in here.')}</p>
{/if}

<style>
	h2 {
		margin-top: 2rem;
		font-size: 1.2rem;
	}
	h2 a {
		color: inherit;
	}
	article {
		padding: 0.6rem 0;
		border-bottom: 1px solid var(--line);
	}
	h3 {
		margin: 0 0 0.4rem;
		font-size: 1rem;
	}
	h3 .muted {
		font-weight: normal;
		margin-left: 0.4rem;
	}
	.parts {
		list-style: none;
		margin: 0;
		padding: 0;
		display: flex;
		flex-wrap: wrap;
		gap: 0.5rem;
	}
	.parts li {
		display: flex;
		align-items: stretch;
		background: var(--surface);
		border: 1px solid var(--line);
		border-radius: var(--radius);
	}
	/* Large enough for a thumb. */
	.parts a {
		display: flex;
		align-items: center;
		gap: 0.5rem;
		min-height: 2.75rem;
		padding: 0 0.75rem;
	}
	.save {
		border-left: 1px solid var(--line);
	}
</style>
