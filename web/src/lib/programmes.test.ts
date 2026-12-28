// SPDX-License-Identifier: AGPL-3.0-or-later
import { expect, it } from 'vitest';
import type { MyEnsemble, Programme, ProgrammeItem } from './api/index.js';
import { today } from './dates.js';
import { clockAfter, lacks, played, setList, timed, unchanged } from './programmes.js';

const work = (id: string, duration_seconds: number | null, more = {}): ProgrammeItem => ({
	work: { id, title: id.toUpperCase(), composer: 'C', ...more },
	duration_seconds
});
const items = [work('b', 270), { label: 'Interval', duration_seconds: 900, note: 'Bar' }, work('a', null)];

it('says when what is played', () => {
	expect(clockAfter('19:30', 90)).toBe('19:31');
	expect(clockAfter('23:50', 1200)).toBe('00:10');
	const { rows, total } = timed({ items });
	expect(rows.map(({ start, number }) => [start, number])).toEqual([
		[0, 1],
		[270, null],
		[1170, 2]
	]);
	expect(total).toBe(1170);
});

it('sends back what it was given', () => {
	expect(items.map(unchanged)).toEqual([
		{ kind: 'work', work: 'b', note: undefined },
		{ kind: 'break', label: 'Interval', duration_seconds: 900, note: 'Bar' },
		{ kind: 'work', work: 'a', note: undefined }
	]);
});

it('lists works for a society and what is missing', () => {
	expect(setList({ items }).map((row) => [row[0], row[1], row[7]])).toEqual([
		['1', 'B', '4:30'],
		['2', 'A', '']
	]);
	expect(items.map(lacks)).toEqual([false, false, true]);
	expect(lacks(work('a', 1, { arranger: 'X' }))).toBe(true);
	expect(lacks(work('a', 1, { composer: null }))).toBe(true);
});

it('shows the works someone plays in the order of the concert', () => {
	const works = ['a', 'c', 'b'].map((id) => ({ id, title: id, parts: [] })) as MyEnsemble['works'];
	expect(played({ items } as Programme, works).map(({ id }) => id)).toEqual(['b', 'a']);
	expect(today(new Date(2027, 3, 5))).toBe('2027-04-05');
});
