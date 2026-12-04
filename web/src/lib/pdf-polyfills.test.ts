// SPDX-License-Identifier: AGPL-3.0-or-later
import { afterEach, describe, expect, it, vi } from 'vitest';

describe('Promise.withResolvers polyfill', () => {
	afterEach(() => {
		vi.resetModules();
	});

	it('adds withResolvers where it is missing, and the promise settles through it', async () => {
		const original = Promise.withResolvers;
		// @ts-expect-error simulating an old browser
		delete Promise.withResolvers;
		try {
			expect(typeof Promise.withResolvers).toBe('undefined');
			await import('./pdf-polyfills');
			const { promise, resolve } = Promise.withResolvers<number>();
			resolve(7);
			await expect(promise).resolves.toBe(7);
			const failing = Promise.withResolvers<number>();
			failing.reject(new Error('no'));
			await expect(failing.promise).rejects.toThrow('no');
		} finally {
			Object.defineProperty(Promise, 'withResolvers', {
				value: original,
				configurable: true,
				writable: true
			});
		}
	});
});
