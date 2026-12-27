// SPDX-License-Identifier: AGPL-3.0-or-later
// Every page of the app by path; the first that fits wins.
import { at, type Route } from '#lib/router.svelte.js';

export const routes: Route[] = [
	{ pattern: at('/'), load: () => import('./pages/Home.svelte') },
	{ pattern: at('/instruments'), load: () => import('./pages/Instruments.svelte') },
	{ pattern: at('/people'), load: () => import('./pages/People.svelte') },
	{ pattern: at('/setup'), load: () => import('./pages/Setup.svelte') }
];
