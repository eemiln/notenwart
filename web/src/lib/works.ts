// SPDX-License-Identifier: AGPL-3.0-or-later
import type { Work, NewWork } from './api/index.js';

/**
 * The body for saving a work with some fields changed. `PUT /works/{work}` replaces every field, so every save starts
 * from the whole work – a field added later is never lost by a form that does not know it.
 */
export function workInput(work: Work, changes: Partial<NewWork> = {}): NewWork {
	return {
		title: work.title,
		composer: work.composer,
		arranger: work.arranger,
		publisher: work.publisher,
		lyricist: work.lyricist,
		society_number: work.society_number,
		archive_location: work.archive_location,
		instrumentation: work.instrumentation,
		difficulty: work.difficulty,
		duration_seconds: work.duration_seconds,
		source: work.source,
		notes: work.notes,
		tags: work.tags,
		...changes
	};
}
