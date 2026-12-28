// SPDX-License-Identifier: AGPL-3.0-or-later
// The notices of whoever is signed in. kernoid keeps them, from every program here; its own web app shows them only where it
// has mail and calendars too, so they are read here.
import { headers } from './api/index.js';

const INBOX = '/v1/account/notifications';
/** Where one chooses how notices come. */
export const WAYS = '/app/#/account/notifications';

export interface Notice {
	id: string;
	title: string | null;
	text: string | null;
	link: string | null;
	created: string;
	isRead: boolean;
}

export const notices = $state({ unread: 0 });

async function read(query: string): Promise<{ notices: Notice[]; total: number } | null> {
	const response = await fetch(`${INBOX}?${query}`, { headers }).catch(() => null);
	return response?.ok ? response.json().catch(() => null) : null;
}

/** The newest ones; `null` without an answer. */
export async function newest(): Promise<Notice[] | null> {
	return (await read('limit=100'))?.notices ?? null;
}

export async function countNotices() {
	const inbox = await read('unread=true&limit=1');
	// Without an answer the last count stays.
	if (inbox) notices.unread = inbox.total;
}

export async function markRead(ids: string[]) {
	for (const id of ids) {
		await fetch(`${INBOX}/${id}`, {
			method: 'PUT',
			// Whoever follows its link leaves the page.
			keepalive: true,
			headers: { ...headers, 'content-type': 'application/json' },
			body: JSON.stringify({ isRead: true })
		}).catch(() => null);
	}
	await countNotices();
}

/** Counts now and whenever the page is looked at again. */
export function watchNotices(): () => void {
	const look = () => {
		if (document.visibilityState === 'visible') void countNotices();
	};
	look();
	document.addEventListener('visibilitychange', look);
	return () => document.removeEventListener('visibilitychange', look);
}
