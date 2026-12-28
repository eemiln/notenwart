// SPDX-License-Identifier: AGPL-3.0-or-later
import { expect, test } from 'vitest';
import { bytes, open } from './setup.js';

test('an optional step is never open', () => {
	const step = (name: 'logo' | 'music' | 'people', done: boolean, optional = false) => ({
		step: name,
		done,
		optional,
		ticked: false
	});
	const steps = [step('logo', false, true), step('music', false), step('people', true)];
	expect(open(steps).map((one) => one.step)).toEqual(['music']);
});

test('sizes', () => {
	expect(bytes(209715200, 'en')).toBe('200 MB');
	expect(bytes(1610612736, 'de')).toBe('1,5 GB');
	expect(bytes(12, 'en')).toBe('12 B');
});
