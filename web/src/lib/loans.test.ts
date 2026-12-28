// SPDX-License-Identifier: AGPL-3.0-or-later
import { expect, it } from 'vitest';
import { lent, overdue } from './loans.js';

it('knows which loans are overdue', () => {
	expect(overdue({ due_on: '2027-01-04', returned_on: null }, '2027-01-05')).toBe(true);
	expect(overdue({ due_on: '2027-01-05', returned_on: null }, '2027-01-05')).toBe(false);
	expect(overdue({ due_on: '2027-01-04', returned_on: '2027-01-04' }, '2027-01-05')).toBe(false);
	expect(overdue({ due_on: null, returned_on: null }, '2027-01-05')).toBe(false);
});

it('says how many copies only if there are several', () => {
	expect(lent({ item: 'Horn 1', quantity: 1 })).toBe('Horn 1');
	expect(lent({ item: 'Horn 1', quantity: 2 })).toBe('Horn 1 × 2');
});
