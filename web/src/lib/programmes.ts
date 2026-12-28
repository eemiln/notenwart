// SPDX-License-Identifier: AGPL-3.0-or-later
// Concerts: when what is played, and what a performing rights society wants to know.
import type { MyEnsemble, NewItem, Programme, ProgrammeItem } from './api/index.js';
import { formatDuration } from './durations.js';

/** The time of day `seconds` after a start like "19:30"; past midnight it begins anew. */
export function clockAfter(start: string, seconds: number): string {
	const [hours = 0, minutes = 0] = start.split(':').map(Number);
	const total = Math.floor((hours * 3600 + minutes * 60 + seconds) / 60) % (24 * 60);
	const two = (n: number) => String(n).padStart(2, '0');
	return `${two(Math.floor(total / 60))}:${two(total % 60)}`;
}

/** What is played with its number among the works, and the seconds from the beginning until then; what has no duration
 * counts as nothing. */
export function timed({ items }: Pick<Programme, 'items'>) {
	let [total, number] = [0, 0];
	const rows = items.map((item) => {
		const row = { ...item, number: item.work ? ++number : null, start: total };
		total += item.duration_seconds ?? 0;
		return row;
	});
	return { rows, total };
}

/** An item as it is sent back. */
export function unchanged({ work, label, duration_seconds, note }: ProgrammeItem): NewItem {
	return work ? { kind: 'work', work: work.id, note } : { kind: 'break', label: label ?? '', duration_seconds, note };
}

/** Whether what a society asks for is missing: without a publisher only what was arranged needs one. */
export function lacks({ work, duration_seconds }: ProgrammeItem): boolean {
	return !!work && (!work.composer || duration_seconds == null || (!!work.arranger && !work.publisher));
}

/** The works of a programme someone has parts of, in its order. */
export function played(programme: Programme, works: MyEnsemble['works']): MyEnsemble['works'] {
	return programme.items.flatMap(({ work }) => works.filter(({ id }) => id === work?.id));
}

/** The rows of the works for a society, after their headings. */
export function setList({ items }: Pick<Programme, 'items'>): string[][] {
	const works = items.flatMap(({ work, duration_seconds }) => (work ? [{ ...work, duration_seconds }] : []));
	return works.map((work, i) => [
		String(i + 1),
		work.title,
		work.composer ?? '',
		work.lyricist ?? '',
		work.arranger ?? '',
		work.publisher ?? '',
		work.society_number ?? '',
		formatDuration(work.duration_seconds)
	]);
}
