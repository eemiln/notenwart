// SPDX-License-Identifier: AGPL-3.0-or-later
import { expect, it } from 'vitest';
import type { Stroke } from './api/index.js';
import { hit, merge, svgPath, thin, toPage, type Point } from './strokes.js';

const stroke = (...points: Point[]): Stroke => ({ tool: 'pen', colour: '#000000', width: 0.004, points });

it('takes points to the page and keeps them on it', () => {
	expect(toPage(50, 150, 200, 300)).toEqual([0.25, 0.5]);
	expect(toPage(-10, 400, 200, 300)).toEqual([0, 1]);
});

it('drops points that are too close, and keeps both ends', () => {
	const points: Point[] = [
		[0, 0],
		[0.0005, 0],
		[0.01, 0],
		[0.0101, 0]
	];
	expect(thin(points)).toEqual([
		[0, 0],
		[0.01, 0],
		[0.0101, 0]
	]);
	const long = Array.from({ length: 9000 }, (_, i): Point => [i % 2 ? 1 : 0, i / 9000]);
	expect(thin(long.map(([x, y]) => [x * 0.003, y])).length).toBeLessThanOrEqual(2000);
});

it('draws paths, a single point as a dot', () => {
	expect(svgPath([[0.5, 0.5]], 100, 200)).toBe('M50.0 100.0 L50.0 100.0');
	const line = [
		[0, 0],
		[1, 1]
	];
	expect(svgPath(line, 100, 200)).toBe('M0.0 0.0 L100.0 200.0');
	expect(svgPath([], 100, 200)).toBe('');
});

it('finds the topmost stroke near a point', () => {
	const strokes = [stroke([0.1, 0.1], [0.5, 0.1]), stroke([0.3, 0.05], [0.3, 0.15]), stroke([0.8, 0.8])];
	expect(hit(strokes, [0.3, 0.1], 1)).toBe(1);
	expect(hit(strokes, [0.45, 0.105], 1)).toBe(0);
	expect(hit(strokes, [0.81, 0.8], 1)).toBe(2);
	expect(hit(strokes, [0.9, 0.3], 1)).toBe(-1);
});

it('brings what two devices wrote together', () => {
	const [a, b, c, d] = [stroke([0, 0]), stroke([0.1, 0]), stroke([0.2, 0]), stroke([0.3, 0])];
	// Here `b` was erased and `c` drawn, there `a` was erased and `d` drawn.
	expect(merge({ 1: [a, b] }, { 1: [a, c] }, { 1: [b, d] })).toEqual({ 1: [d, c] });
	expect(merge({}, { 1: [a] }, { 2: [b] })).toEqual({ 1: [a], 2: [b] });
	expect(merge({ 1: [a] }, {}, { 1: [a] })).toEqual({});
	// Done once more it changes nothing.
	expect(merge({}, { 1: [a] }, { 1: [a] })).toEqual({ 1: [a] });
});
