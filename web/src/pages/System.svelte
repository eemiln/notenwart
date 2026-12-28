<!-- SPDX-License-Identifier: AGPL-3.0-or-later -->
<!-- For admins: setting the library up step by step, and what this server can do. -->
<script lang="ts">
	import { api, message, type System } from '#lib/api/index.js';
	import { notify } from '#lib/dialog.svelte.js';
	import { i18n, t } from '#lib/i18n/index.svelte.js';
	import { countNotices } from '#lib/notices.svelte.js';
	import { at } from '#lib/router.svelte.js';
	import { session } from '#lib/session.svelte.js';
	import { bytes, open } from '#lib/setup.js';
	import Icon from '#lib/components/Icon.svelte';

	type Step = System['steps'][number]['step'];

	const isAdmin = $derived(session.status?.library?.role === 'admin');
	let system = $state<System | null>(null);
	let sending = $state(false);
	let error = $state('');

	async function load() {
		const { data, error: failure } = await api.GET('/notenwart/api/v1/system');
		if (data) system = data;
		else error = message(failure);
	}

	$effect(() => {
		if (isAdmin) void load();
	});

	async function tick(step: Step, done: boolean) {
		const { error: failure } = await api.PUT('/notenwart/api/v1/system/steps/{step}', {
			params: { path: { step } },
			body: { done }
		});
		if (failure) notify(message(failure), 'error');
		await load();
	}

	async function tryNotice() {
		sending = true;
		const { error: failure } = await api.POST('/notenwart/api/v1/system/notice');
		sending = false;
		if (failure) return notify(message(failure), 'error');
		notify(t('A notice is on its way to you.'));
		await countNotices();
	}

	const steps = $derived<Record<Step, { title: string; text: string; href?: string }>>({
		logo: { title: t('Logo'), text: t('Shown at the top of every page, to everyone in the library.'), href: at('/settings') },
		instruments: {
			title: t('Check the instruments'),
			text: t('Spellings your organisation uses, instruments that are missing, the order of families.'),
			href: at('/instruments')
		},
		ensembles: {
			title: t('Create the ensembles'),
			text: t('Choirs, orchestras, classes, courses.'),
			href: at('/ensembles')
		},
		people: {
			title: t('Add people'),
			text: t('One by one or from a spreadsheet, with their ensembles and instruments.'),
			href: at('/people')
		},
		music: {
			title: t('Bring in the music'),
			text: t('Import a folder (e.g. a Google Drive download) or upload works one by one.'),
			href: at('/works/import')
		},
		mail: {
			title: t('Email'),
			text: t('For notices by mail, the operator enters a mail server in the settings of this server.')
		},
		notice: {
			title: t('Try a notice'),
			text: t('To yourself, on every way you chose for your account. Tick it when it has arrived everywhere.'),
			href: at('/notices')
		},
		backups: {
			title: t('Back up regularly'),
			text: t('The database and the files of the server, every night, with a copy somewhere else. Its two keys are kept apart from them.')
		}
	});
</script>

<h1>{t('System')}</h1>

{#if !isAdmin}
	<p class="muted">{t('Only admins see the system.')}</p>
{:else if system}
	{@const left = open(system.steps)}
	<section>
		<h2>{t('Setting up')}</h2>
		<p class="muted">
			{left.length
				? t('{done} of {total} steps done.', {
						done: system.steps.filter((one) => one.done && !one.optional).length,
						total: system.steps.filter((one) => !one.optional).length
					})
				: t('Everything is set up.')}
		</p>
		<ol>
			{#each system.steps as { step, done, optional, ticked } (step)}
				{@const { title, text, href } = steps[step]}
				<li class:done>
					<span class="mark" role="img" aria-label={done ? t('Done') : t('Open')}>
						{#if done}<Icon name="check" size={16} />{/if}
					</span>
					<div class="what">
						<strong>
							{#if href}<a {href}>{title}</a>{:else}{title}{/if}
							{#if optional}<span class="muted">({t('optional')})</span>{/if}
						</strong>
						<span class="muted">{text}</span>
					</div>
					<span class="actions">
						{#if step === 'notice'}
							<button disabled={sending} onclick={tryNotice}>{t('Send')}</button>
						{/if}
						{#if ticked}
							<button onclick={() => tick(step, !done)}>{done ? t('Not done') : t('Tick off')}</button>
						{/if}
					</span>
				</li>
			{/each}
		</ol>
	</section>

	<section>
		<h2>{t('This server')}</h2>
		<dl>
			<dt>{t('Version')}</dt>
			<dd>notenwart {system.version}</dd>
			<dt>{t('Address')}</dt>
			<dd>{system.public_url}</dd>
			<dt>{t('Email')}</dt>
			<dd>{system.mail ? t('on') : t('off')}</dd>
			<dt>{t('Files')}</dt>
			<dd>{t('up to {size} per file', { size: bytes(system.largest_upload, i18n.locale) })}</dd>
			<dt>{t('Reading sheet music')}</dt>
			<dd>
				{[t('text in PDFs'), system.ocr && t('scans (OCR)'), system.ai && t('first pages with an AI')]
					.filter(Boolean)
					.join(' · ')}
			</dd>
			<dt>{t('Contents')}</dt>
			<dd>
				{t('People: {people} · Ensembles: {ensembles} · Works: {works} · Parts: {parts} · Recordings: {recordings}', {
					people: system.people,
					ensembles: system.ensembles,
					works: system.works,
					parts: system.parts,
					recordings: system.recordings
				})}
			</dd>
		</dl>
	</section>

	<section>
		<h2>{t('Data protection')}</h2>
		<p>
			{t(
				'Everyone gets a copy of their data, or asks for its deletion, in their own account. For somebody else, an administrator of the organisation does it.'
			)}
		</p>
		<p>
			<a href="/app/#/account/privacy">{t('My data')}</a> ·
			<a href="/app/#/admin/privacy">{t('Requests of the organisation')}</a>
		</p>
	</section>
{:else if !error}
	<p class="muted">{t('Loading…')}</p>
{/if}
{#if error}<p class="error" role="alert">{error}</p>{/if}

<style>
	h2 {
		margin-top: 1.5rem;
		font-size: 1.2rem;
	}
	ol {
		list-style: none;
		margin: 0;
		padding: 0;
		border-top: 1px solid var(--line);
	}
	li {
		display: flex;
		flex-wrap: wrap;
		align-items: center;
		gap: 0.5rem 0.75rem;
		padding: 0.6rem 0;
		border-bottom: 1px solid var(--line);
	}
	.mark {
		flex: none;
		display: inline-flex;
		align-items: center;
		justify-content: center;
		width: 1.5rem;
		height: 1.5rem;
		border: 2px solid var(--line-strong);
		border-radius: 50%;
	}
	.done .mark {
		border-color: var(--success);
		background: var(--success);
		color: var(--bg);
	}
	.what {
		flex: 1 1 14rem;
		display: flex;
		flex-direction: column;
	}
	.what .muted {
		font-weight: normal;
	}
	.actions {
		display: flex;
		gap: 0.5rem;
	}
	dl {
		display: grid;
		grid-template-columns: max-content 1fr;
		gap: 0.35rem 1.25rem;
	}
	dt {
		color: var(--muted);
	}
	dd {
		margin: 0;
		overflow-wrap: anywhere;
	}
</style>
