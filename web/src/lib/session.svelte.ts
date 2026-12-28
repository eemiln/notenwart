// SPDX-License-Identifier: AGPL-3.0-or-later
// Who is signed in and where they stand, shared by all pages.
import { api, endSession, message, signIn, type Role, type Status } from './api/index.js';
import { notify } from './dialog.svelte.js';
import { t } from './i18n/index.svelte.js';

export const session = $state<{ status: Status | null; error: string }>({ status: null, error: '' });

export async function loadSession() {
	try {
		const { data, error, response } = await api.GET('/notenwart/api/v1/status');
		session.status = data ?? null;
		// Without a session the browser is on its way to the sign-in page.
		session.error = data || response.status === 401 ? '' : message(error);
	} catch {
		session.error = t('The server does not answer.');
	}
}

export async function signOut() {
	if (await endSession().catch(() => false)) signIn();
	else notify(t('Something went wrong. Try again.'), 'error');
}

export const roleNames: Record<Role, string> = {
	admin: 'Admin',
	library: 'Library staff',
	leader: 'Leader',
	member: 'Member'
};

/** Whether whoever is signed in changes the library and every ensemble. */
export function isStaff(): boolean {
	const role = session.status?.library?.role;
	return role === 'admin' || role === 'library';
}

/** Whether they see works in full: the staff all of them, leaders those of their ensembles. */
export function readsLibrary(): boolean {
	return isStaff() || session.status?.library?.role === 'leader';
}
