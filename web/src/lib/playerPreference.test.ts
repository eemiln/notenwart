// SPDX-License-Identifier: AGPL-3.0-or-later
import { afterEach, beforeEach, expect, it, vi } from 'vitest';

const KEY = 'notenwart.player';

/** A tiny localStorage, so the module can be loaded afresh with any stored value. */
function memoryStorage(initial: Record<string, string> = {}) {
	const data = new Map(Object.entries(initial));
	return {
		getItem: (k: string) => data.get(k) ?? null,
		setItem: (k: string, v: string) => void data.set(k, v),
		removeItem: (k: string) => void data.delete(k),
		data
	};
}

async function load(storage = memoryStorage()) {
	vi.resetModules();
	vi.stubGlobal('window', {});
	vi.stubGlobal('localStorage', storage);
	return { storage, ...(await import('./playerPreference.svelte.js')) };
}

beforeEach(() => vi.resetModules());
afterEach(() => vi.unstubAllGlobals());

it('shows the player by default', async () => {
	const { playerDefault, playerView } = await load();
	expect(playerDefault.shown).toBe(true);
	expect(playerView.shown).toBe(true);
});

it('starts hidden when the account setting says so', async () => {
	const { playerDefault, playerView } = await load(memoryStorage({ [KEY]: 'hidden' }));
	expect(playerDefault.shown).toBe(false);
	expect(playerView.shown).toBe(false);
});

it('remembers the default on the device and applies it at once', async () => {
	const { storage, playerDefault, playerView, setPlayerDefault } = await load();
	setPlayerDefault(false);
	expect(storage.data.get(KEY)).toBe('hidden');
	expect(playerDefault.shown).toBe(false);
	expect(playerView.shown).toBe(false);
	setPlayerDefault(true);
	expect(storage.data.has(KEY)).toBe(false);
	expect(playerView.shown).toBe(true);
});

it('the player button changes this visit only, not the default', async () => {
	const { storage, playerDefault, playerView, setPlayerShown } = await load();
	setPlayerShown(false);
	expect(playerView.shown).toBe(false);
	expect(playerDefault.shown).toBe(true);
	expect(storage.data.has(KEY)).toBe(false);
});

it('works when the storage is unavailable', async () => {
	const broken = {
		getItem: () => {
			throw new Error('denied');
		},
		setItem: () => {
			throw new Error('denied');
		},
		removeItem: () => {
			throw new Error('denied');
		}
	};
	const { playerDefault, setPlayerDefault } = await load(broken as never);
	expect(playerDefault.shown).toBe(true);
	setPlayerDefault(false);
	expect(playerDefault.shown).toBe(false);
});
