// SPDX-License-Identifier: AGPL-3.0-or-later
// Every page of the app by path; the first that fits wins.
import { at, type Route } from '#lib/router.svelte.js';

export const routes: Route[] = [
	{ pattern: at('/'), load: () => import('./pages/Home.svelte') },
	{ pattern: at('/works'), load: () => import('./pages/Works.svelte') },
	{ pattern: at('/works/import'), load: () => import('./pages/WorksImport.svelte') },
	{ pattern: at('/works/[id]'), load: () => import('./pages/Work.svelte') },
	{ pattern: at('/notices'), load: () => import('./pages/Notices.svelte') },
	{ pattern: at('/loans'), load: () => import('./pages/Loans.svelte') },
	{ pattern: at('/ensembles'), load: () => import('./pages/Ensembles.svelte') },
	{ pattern: at('/ensembles/[id]'), load: () => import('./pages/Ensemble.svelte') },
	{ pattern: at('/programmes/[id]'), load: () => import('./pages/RunningOrder.svelte') },
	{ pattern: at('/programmes/[id]/set-list'), load: () => import('./pages/SetList.svelte') },
	{ pattern: at('/instruments'), load: () => import('./pages/Instruments.svelte') },
	{ pattern: at('/view/[id]'), load: () => import('./pages/View.svelte') },
	{ pattern: at('/guest'), load: () => import('./pages/Guest.svelte') },
	{ pattern: at('/people'), load: () => import('./pages/People.svelte') },
	{ pattern: at('/settings'), load: () => import('./pages/Settings.svelte') },
	{ pattern: at('/system'), load: () => import('./pages/System.svelte') },
	{ pattern: at('/setup'), load: () => import('./pages/Setup.svelte') }
];
