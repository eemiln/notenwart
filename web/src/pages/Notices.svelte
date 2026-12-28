<!-- SPDX-License-Identifier: AGPL-3.0-or-later -->
<!-- What somebody was told, newest first. -->
<script lang="ts">
	import { i18n, t } from '#lib/i18n/index.svelte.js';
	import { markRead, newest, type Notice, WAYS } from '#lib/notices.svelte.js';

	let items = $state<Notice[]>([]);
	let asked = $state(false);
	let failed = $state(false);
	const unread = $derived(items.filter((one) => !one.isRead).map((one) => one.id));

	async function load() {
		const found = await newest();
		if (found) items = found;
		failed = !found;
		asked = true;
	}

	$effect(() => {
		void load();
	});

	async function read(ids: string[]) {
		await markRead(ids);
		await load();
	}

	/** A page of this server only: what else a notice links to is not opened from here. */
	function page(link: string | null) {
		const url = link ? URL.parse(link) : null;
		return url?.origin === location.origin ? url.href : null;
	}
</script>

<header>
	<h1>{t('Notices')}</h1>
	{#if unread.length}<button onclick={() => read(unread)}>{t('Mark all as read')}</button>{/if}
</header>
<p class="muted"><a href={WAYS}>{t('Choose which ones come, and how')}</a></p>

{#if !asked}
	<p class="muted">{t('Loading…')}</p>
{:else if failed}
	<p class="error" role="alert">{t('No connection to the server.')}</p>
{:else if !items.length}
	<p class="muted">{t('Nothing new.')}</p>
{:else}
	<ul>
		{#each items as item (item.id)}
			{@const href = page(item.link)}
			<li class:unread={!item.isRead}>
				<div class="what">
					{#if href}
						<a {href} onclick={() => void markRead([item.id])}>{item.title}</a>
					{:else}
						<span>{item.title}</span>
					{/if}
					{#if item.text}<span class="muted text">{item.text}</span>{/if}
					<time class="muted" datetime={item.created}>
						{new Date(item.created).toLocaleString(i18n.locale, { dateStyle: 'medium', timeStyle: 'short' })}
					</time>
				</div>
				{#if !item.isRead}
					<button class="link" onclick={() => read([item.id])}>{t('Read')}</button>
				{/if}
			</li>
		{/each}
	</ul>
{/if}

<style>
	header {
		display: flex;
		flex-wrap: wrap;
		align-items: center;
		justify-content: space-between;
		gap: 0.5rem;
	}
	ul {
		list-style: none;
		margin: 0;
		padding: 0;
		border-top: 1px solid var(--line);
	}
	li {
		display: flex;
		align-items: center;
		justify-content: space-between;
		gap: 1rem;
		padding: 0.6rem 0.25rem;
		border-bottom: 1px solid var(--line);
	}
	.what {
		display: flex;
		flex-direction: column;
		min-width: 0;
		overflow-wrap: anywhere;
	}
	.unread .what > :first-child {
		font-weight: 600;
	}
	.text {
		white-space: pre-line;
	}
	time {
		font-size: 0.85rem;
	}
</style>
