// SPDX-License-Identifier: AGPL-3.0-or-later
// The geometry of what is written on parts. Strokes are in shares of the page, so that they fit every screen and zoom.
import type { Stroke } from './api/index.js';

/** Strokes by page, from 1. */
export type Pages = Record<string, Stroke[]>;
export type Point = [number, number];

export interface Pen {
	tool: Stroke['tool'];
	colour: string;
}
export type Tool = Pen | 'eraser';

/** Ink in three colours, and a highlighter. */
export const pens: Pen[] = [
	{ tool: 'pen', colour: '#1d2b45' },
	{ tool: 'pen', colour: '#c62828' },
	{ tool: 'pen', colour: '#1565c0' },
	{ tool: 'highlighter', colour: '#f2c200' }
];

export const widths: Record<Stroke['tool'], number> = { pen: 0.0035, highlighter: 0.02 };

/** The most points of one stroke the server takes. */
const POINTS = 2000;

const share = (value: number) => Math.round(Math.min(1, Math.max(0, value)) * 10000) / 10000;

/** Where on a page of this size, in shares of it. */
export function toPage(x: number, y: number, width: number, height: number): Point {
	return [share(x / width), share(y / height)];
}

/** Without the points hardly away from the one before, and no more than the server takes; both ends stay. */
export function thin(points: Point[], least = 0.002): Point[] {
	const [first, last] = [points[0], points.at(-1)];
	if (!first || !last || points.length <= 2) return points;
	const kept = [first];
	let before = first;
	for (const point of points.slice(1, -1)) {
		if (Math.hypot(point[0] - before[0], point[1] - before[1]) < least) continue;
		kept.push(point);
		before = point;
	}
	kept.push(last);
	return kept.length > POINTS ? thin(points, least * 2) : kept;
}

/** An SVG path through the points on a page of this size; a single one is a dot. */
export function svgPath(points: number[][], width: number, height: number): string {
	const [first, ...rest] = points.map(([x = 0, y = 0]) => `${(x * width).toFixed(1)} ${(y * height).toFixed(1)}`);
	if (first === undefined) return '';
	return `M${first} L${rest.length ? rest.join(' L') : first}`;
}

/** How far a point is from the line between two others, in widths of the page. */
function distance(point: number[], from: number[], to: number[], aspect: number): number {
	const flat = ([x = 0, y = 0]: number[]): Point => [x, y * aspect];
	const [[px, py], [ax, ay], [bx, by]] = [flat(point), flat(from), flat(to)];
	const [dx, dy] = [bx - ax, by - ay];
	const length = dx * dx + dy * dy;
	const along = length ? Math.max(0, Math.min(1, ((px - ax) * dx + (py - ay) * dy) / length)) : 0;
	return Math.hypot(px - (ax + along * dx), py - (ay + along * dy));
}

/** The topmost stroke at a point, or -1. `aspect` is the height of the page by its width. */
export function hit(strokes: Stroke[], point: Point, aspect: number, reach = 0.015): number {
	return strokes.findLastIndex(({ points, width }) =>
		points.some((at, i) => distance(point, points[i - 1] ?? at, at, aspect) <= reach + width / 2)
	);
}

const name = (stroke: Stroke) => JSON.stringify([stroke.tool, stroke.colour, stroke.width, stroke.points]);

/** What was changed from `base` to `mine`, done to `theirs`: strokes added and strokes removed, on either side. */
export function merge(base: Pages, mine: Pages, theirs: Pages): Pages {
	const merged: Pages = {};
	for (const page of new Set([...Object.keys(mine), ...Object.keys(theirs)])) {
		const names = (pages: Pages) => new Set((pages[page] ?? []).map(name));
		const [before, now, there] = [names(base), names(mine), names(theirs)];
		const strokes = [
			...(theirs[page] ?? []).filter((stroke) => !before.has(name(stroke)) || now.has(name(stroke))),
			...(mine[page] ?? []).filter((stroke) => !before.has(name(stroke)) && !there.has(name(stroke)))
		];
		if (strokes.length) merged[page] = strokes;
	}
	return merged;
}
