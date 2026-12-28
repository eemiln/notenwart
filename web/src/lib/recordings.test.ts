// SPDX-License-Identifier: AGPL-3.0-or-later
import { expect, it } from 'vitest';
import type { Recording } from './api/index.js';
import { again, forPart, press, titleOf } from './recordings.js';

const one = (id: string, kind: 'full' | 'practice', part: string | null) => ({ id, kind, part, title: id }) as Recording;

it('has what is for the part first, then the whole work', () => {
	const all = [one('alto', 'practice', 'a'), one('concert', 'full', null), one('soprano', 'practice', 's')];
	expect(forPart(all, 's').map(({ id }) => id)).toEqual(['soprano', 'concert', 'alto']);
});

it('takes the title from the name of the file', () => {
	expect(titleOf('Sopran_langsam.m4a')).toBe('Sopran langsam');
	expect(titleOf('.mp3')).toBe('.mp3');
});

it('repeats a passage from A to B', () => {
	const from = press(null, 4);
	expect(again(from, 9)).toBe(null);
	const passage = press(from, 7);
	expect(passage).toEqual([4, 7]);
	expect(press(from, 2)).toEqual([2, 4]);
	expect(again(passage, 6.9)).toBe(null);
	expect(again(passage, 7)).toBe(4);
	expect(press(passage, 5)).toBe(null);
});
