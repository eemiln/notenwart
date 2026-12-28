// SPDX-License-Identifier: AGPL-3.0-or-later
import type { Recording } from './api/index.js';

/** What the file picker offers: audio only. */
export const AUDIO = 'audio/*,.mp3,.m4a,.m4b,.aac,.wav,.flac,.ogg,.oga,.opus,.weba,.webm,.aif,.aiff';

/** For whoever plays a part: what is for this part first, then the whole work, then what is for others. */
export function forPart(recordings: Recording[], part: string): Recording[] {
	const rank = (one: Recording) => (one.part === part ? 0 : one.kind === 'full' ? 1 : 2);
	return recordings.toSorted((a, b) => rank(a) - rank(b) || a.title.localeCompare(b.title));
}

/** "Sopran_langsam.mp3" → "Sopran langsam". */
export function titleOf(file: string): string {
	const title = file.replace(/\.[a-z0-9]{2,5}$/i, '').replaceAll('_', ' ');
	return title.trim().slice(0, 120) || file.slice(0, 120);
}

/** A passage to repeat: its start, and its end once that is set. */
export type Passage = [from: number, to?: number] | null;

/** The next press at `time`: sets the start, then the end, then ends the repetition. */
export function press(passage: Passage, time: number): Passage {
	if (!passage) return [time];
	const [from, to] = passage;
	if (to !== undefined) return null;
	return time > from ? [from, time] : [time, from];
}

/** Where to go on when `time` is reached in a repeated passage. */
export function again(passage: Passage, time: number): number | null {
	return passage?.[1] !== undefined && time >= passage[1] ? passage[0] : null;
}

/** How long an audio file is, as the browser reads it; null if it cannot. */
export function lengthOf(file: File): Promise<number | null> {
	return new Promise((resolve) => {
		const audio = document.createElement('audio');
		const url = URL.createObjectURL(file);
		const done = (seconds: number | null) => {
			URL.revokeObjectURL(url);
			resolve(seconds);
		};
		audio.preload = 'metadata';
		audio.onloadedmetadata = () => done(Number.isFinite(audio.duration) ? audio.duration : null);
		audio.onerror = () => done(null);
		audio.src = url;
	});
}
