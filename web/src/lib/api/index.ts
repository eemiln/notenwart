// SPDX-License-Identifier: AGPL-3.0-or-later
// Typed client for the API in ../api/openapi.json. Regenerate the types with `pnpm api`.
import createClient from 'openapi-fetch';
import type { components, paths } from './schema.js';
import { t } from '../i18n/index.svelte.js';

/** Says that a request comes from this app: kernoid takes changes over a session cookie only with it. */
const headers = { 'kernoid-csrf': '1' };

export const api = createClient<paths>({ baseUrl: '', headers });

/** Where one signs in, and comes back from. */
export function signIn() {
	const next = encodeURIComponent(location.pathname + location.search);
	location.assign(`/login/account?next=${next}`);
}

// An expired or revoked session: sign in again.
api.use({
	onResponse({ response }) {
		if (response.status === 401) signIn();
	}
});

/** Ends the session at the server; true if it did. */
export async function endSession(): Promise<boolean> {
	const response = await fetch('/v1/sessions/current', { method: 'DELETE', headers });
	return response.ok || response.status === 401;
}

type Schemas = components['schemas'];
export type Status = Schemas['StatusView'];
export type Role = Schemas['Role'];
export type Language = Schemas['Language'];
export type Person = Schemas['PersonView'];
export type PasswordLink = Schemas['PasswordLink'];
export type ImportResult = Schemas['ImportResult'];
export type RowProblem = Schemas['RowProblem'];
export type Instrument = Schemas['InstrumentView'];
export type Ensemble = Schemas['EnsembleView'];

/** What the server refuses, by its code. */
export const refusals: Record<string, string> = {
	not_set_up: 'The organisation has no library yet.',
	set_up_already: 'The library is set up already.',
	not_in_library: 'You are not in the library of your organisation.',
	needs_admin: 'Only admins may do this.',
	needs_staff: 'Only admins and the library role may do this.',
	needs_administrator: 'Only an administrator of the organisation may do this.',
	needs_accounts: 'Making accounts and links takes the right to manage the accounts of the organisation.',
	has_more_rights: 'This account has rights you do not have.',
	last_admin: 'The library needs an admin: give someone else the role first.',
	oneself: 'You cannot take yourself out of the library.',
	unknown_person: 'This person is not in the library any more.',
	already_there: 'This person is in the library already.',
	name: 'A name has 1 to 120 characters.',
	address: 'This is not an email address.',
	address_in_use: 'This address is in use at this server by somebody else.',
	rows: 'One import has 1 to 2000 rows.'
};

/** What is wrong with a row of an imported table. */
export const problems: Record<RowProblem, string> = {
	no_name: 'A name has 1 to 120 characters.',
	bad_address: 'This is not an email address.',
	unknown_role: 'Unknown role.',
	two_roles: 'An earlier row gives this person another role.',
	address_in_use: 'This address is in use at this server by somebody else.',
	ensemble_name: 'The name of an ensemble has at most 120 characters.',
	instrument_without_ensemble: 'An instrument needs an ensemble.',
	unknown_instrument: 'Unknown instrument.',
	number_without_instrument: 'A part number needs an instrument.',
	bad_number: 'Part numbers start at 1.'
};

/** What to tell people about an answer that is no success. */
export function message(error: unknown): string {
	const { code, error: said } = (error ?? {}) as { code?: string; error?: string };
	const known = code ? refusals[code] : undefined;
	return known ? t(known) : (said ?? t('Something went wrong. Try again.'));
}
