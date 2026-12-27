// SPDX-License-Identifier: AGPL-3.0-or-later
import { expect, it } from 'vitest';
import type { Work } from './api/index.js';
import { workInput } from './works.js';

it('keeps every field of a work when saving a change', () => {
	const work = {
		id: 'w',
		title: 'Stille Nacht',
		composer: 'Franz Xaver Gruber',
		lyricist: 'Joseph Mohr',
		society_number: '1234567-001',
		tags: ['Weihnachten'],
		created_at: '',
		updated_at: ''
	} as Work;
	const input = workInput(work, { duration_seconds: 210 });
	expect(input).toMatchObject({
		title: 'Stille Nacht',
		lyricist: 'Joseph Mohr',
		society_number: '1234567-001',
		duration_seconds: 210,
		tags: ['Weihnachten']
	});
	expect(Object.keys(input)).not.toContain('id');
});
