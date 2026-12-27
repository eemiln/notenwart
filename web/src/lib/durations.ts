// SPDX-License-Identifier: AGPL-3.0-or-later
// Durations of works: typed as "4:30" (minutes:seconds), "4" (minutes) or "1:02:30".

/** Seconds for "4:30", "4", "1:02:30"; null for nothing typed, NaN for something that is no duration. */
export function parseDuration(text: string): number | null {
	const trimmed = text.trim();
	if (!trimmed) return null;
	if (!/^\d+(:[0-5]?\d){0,2}$/.test(trimmed)) return NaN;
	const [first = 0, second, third] = trimmed.split(':').map(Number);
	if (second === undefined) return first * 60;
	if (third === undefined) return first * 60 + second;
	return first * 3600 + second * 60 + third;
}

/** "4:30", or "1:02:30" from an hour on. */
export function formatDuration(seconds: number | null | undefined): string {
	if (seconds == null) return '';
	const s = Math.round(seconds);
	const two = (n: number) => String(n).padStart(2, '0');
	if (s >= 3600)
		return `${Math.floor(s / 3600)}:${two(Math.floor((s % 3600) / 60))}:${two(s % 60)}`;
	return `${Math.floor(s / 60)}:${two(s % 60)}`;
}
