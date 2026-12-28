// SPDX-License-Identifier: AGPL-3.0-or-later
// How people and ensembles look without a picture – initials on a colour that stays the same for a name –, and pictures
// made smaller in the browser before they are uploaded.
import { API, type Ensemble } from './api/index.js';

/** Colours that carry white text in light and dark mode (the brand's navy and brass among them). */
const PALETTE = [
	'#1D2B45',
	'#8A5A12',
	'#2F6B4F',
	'#7A2E4A',
	'#3A5A8C',
	'#6B4E9B',
	'#A0522D',
	'#2E6E73'
];

/** "Musik- und Kunstschule Seestadt" → "MS", "Anna" → "A", "Kammerchor am Tor 3" → "KT". */
export function initials(name: string): string {
	const words = name
		.split(/[\s-]+/)
		.filter((w) => /^\p{L}/u.test(w))
		.filter((w, i, all) => i === 0 || i === all.length - 1 || w[0] === w[0]?.toUpperCase());
	const first = words[0]?.[0] ?? '?';
	const last = words.length > 1 ? words.at(-1)?.[0] : '';
	return (first + last).toUpperCase();
}

/** A colour from the palette, always the same for the same name. */
export function colourFor(name: string): string {
	let hash = 0;
	for (const char of name) hash = (hash * 31 + char.codePointAt(0)!) >>> 0;
	return PALETTE[hash % PALETTE.length]!;
}

/** The address of an ensemble's logo; another picture gets another. */
export function ensembleLogo(ensemble: Pick<Ensemble, 'id' | 'logo'>): string | null {
	return ensemble.logo ? `${API}/ensembles/${ensemble.id}/logo?v=${ensemble.logo}` : null;
}

/** The address of the library's logo. */
export function libraryLogo(library: { logo?: string | null } | null | undefined): string | null {
	return library?.logo ? `${API}/library/logo?v=${library.logo}` : null;
}

/** Symbols for ensembles, to pick from. */
export const SYMBOLS = [
	'🎶',
	'🎵',
	'🎼',
	'🎤',
	'🎺',
	'🎷',
	'🎻',
	'🥁',
	'🎹',
	'🎸',
	'🪈',
	'🪕',
	'🪗',
	'🔔',
	'⭐',
	'❤️',
	'🌿',
	'🦉',
	'🐦',
	'🚂'
];
export const COLOURS = PALETTE;

/** Makes a picture at most `max` pixels long and writes it anew – without where it was taken and the like. */
export async function shrink(file: File, max: number): Promise<Blob> {
	const bitmap = await createImageBitmap(file);
	const scale = Math.min(1, max / Math.max(bitmap.width, bitmap.height));
	const canvas = document.createElement('canvas');
	canvas.width = Math.round(bitmap.width * scale);
	canvas.height = Math.round(bitmap.height * scale);
	canvas.getContext('2d')!.drawImage(bitmap, 0, 0, canvas.width, canvas.height);
	bitmap.close();
	// A browser that writes no WebP gives a PNG instead.
	const made = await new Promise<Blob | null>((resolve) => canvas.toBlob(resolve, 'image/webp', 0.88));
	if (!made) throw new Error('no picture');
	return made;
}
