// SPDX-License-Identifier: AGPL-3.0-or-later

/** "1–3, 5, 7–8" for [1, 2, 3, 5, 7, 8]; keeps the given order. */
export function formatPages(pages: number[]): string {
	const runs: { from: number; to: number }[] = [];
	for (const page of pages) {
		const last = runs.at(-1);
		if (last && page === last.to + 1) last.to = page;
		else runs.push({ from: page, to: page });
	}
	return runs.map(({ from, to }) => (from === to ? `${from}` : `${from}–${to}`)).join(', ');
}

/** All pages from `from` to `to`, in either direction. */
export function range(from: number, to: number): number[] {
	const step = from <= to ? 1 : -1;
	return Array.from({ length: Math.abs(to - from) + 1 }, (_, i) => from + i * step);
}
