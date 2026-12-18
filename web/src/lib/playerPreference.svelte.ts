// SPDX-License-Identifier: AGPL-3.0-or-later
// Whether the accompaniment player shows at the bottom of a part. Two levels:
//  - the default, chosen per device on the account page (kept in localStorage, like the theme),
//  - what the viewer shows now: starts from the default, and the player's own button changes only this.

const KEY = 'notenwart.player';

function storedDefault(): boolean {
	try {
		// Shown unless the musician chose to start with it hidden.
		return localStorage.getItem(KEY) !== 'hidden';
	} catch {
		// Private mode: the built-in default.
		return true;
	}
}

const initial = typeof window === 'undefined' ? true : storedDefault();

/** The choice on the account page: does a part open with the player shown? */
export const playerDefault = $state<{ shown: boolean }>({ shown: initial });

/** The state of the viewer right now (starts from the default, kept while moving between parts). */
export const playerView = $state<{ shown: boolean }>({ shown: initial });

/** The player's own show/hide button: for this visit only, the default stays. */
export function setPlayerShown(shown: boolean) {
	playerView.shown = shown;
}

/** The account setting: remembered on this device and applied at once. */
export function setPlayerDefault(shown: boolean) {
	playerDefault.shown = shown;
	playerView.shown = shown;
	try {
		if (shown) localStorage.removeItem(KEY);
		else localStorage.setItem(KEY, 'hidden');
	} catch {
		// Not remembered, still applied.
	}
}
