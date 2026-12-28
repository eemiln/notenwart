// SPDX-License-Identifier: AGPL-3.0-or-later
import { api, type Loan } from './api/index.js';
import { today } from './dates.js';

/** Not returned, and its day has passed. */
export function overdue(loan: Pick<Loan, 'due_on' | 'returned_on'>, on = today()): boolean {
	return !loan.returned_on && !!loan.due_on && loan.due_on < on;
}

/** "Horn 1 × 2" */
export function lent({ item, quantity }: Pick<Loan, 'item' | 'quantity'>): string {
	return quantity > 1 ? `${item} × ${quantity}` : item;
}

/** Marks a loan as returned today. */
export function giveBack({ id, work: _, title: _title, ...loan }: Loan) {
	const path = { loan: id };
	return api.PUT('/notenwart/api/v1/loans/{loan}', { params: { path }, body: { ...loan, returned_on: today() } });
}
