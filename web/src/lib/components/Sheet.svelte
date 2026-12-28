<!-- SPDX-License-Identifier: AGPL-3.0-or-later -->
<!-- A page of a part as the viewer shows it: drawn once to fit, and what is seen of it zoomed in once more on top. -->
<script lang="ts" module>
	export interface Detail {
		bitmap: ImageBitmap;
		/** Where on the page it belongs, as shares of its width and height. */
		left: number;
		top: number;
		width: number;
		height: number;
	}
</script>

<script lang="ts">
	import type { Stroke } from '#lib/api/index.js';
	import { t } from '#lib/i18n/index.svelte.js';
	import { svgPath } from '#lib/strokes.js';

	interface Props {
		number: number;
		/** In CSS pixels, unzoomed. */
		width: number;
		height: number;
		bitmap: ImageBitmap | undefined;
		broken: boolean;
		detail: Detail | undefined;
		/** Only the top half, above the rest of the page before. */
		topHalf?: boolean;
		/** What is written on it, the undermost first. */
		strokes?: Stroke[];
	}
	let { number, width, height, bitmap, broken, detail, topHalf = false, strokes = [] }: Props = $props();

	/** Shows a bitmap in a canvas; redrawn when it is another. */
	function shows(bitmap: ImageBitmap | undefined) {
		return (canvas: HTMLCanvasElement) => {
			if (!bitmap?.width) return;
			canvas.width = bitmap.width;
			canvas.height = bitmap.height;
			canvas.getContext('2d')?.drawImage(bitmap, 0, 0);
		};
	}
</script>

<div
	class="sheet"
	class:top-half={topHalf}
	style:width="{width}px"
	style:height="{height}px"
	data-page={number}
	role="img"
	aria-label={t('Page {n}', { n: number })}
>
	{#if broken}
		<p>{t('This page cannot be drawn. The PDF itself may still open elsewhere.')}</p>
	{:else}
		<canvas class:waiting={!bitmap} {@attach shows(bitmap)}></canvas>
		{#if detail}
			<canvas
				class="detail"
				style:left="{detail.left * 100}%"
				style:top="{detail.top * 100}%"
				style:width="{detail.width * 100}%"
				style:height="{detail.height * 100}%"
				{@attach shows(detail.bitmap)}
			></canvas>
		{/if}
		{#if strokes.length}
			<svg viewBox="0 0 {width} {height}" aria-hidden="true">
				{#each strokes as stroke, i (i)}
					<path
						class:highlighter={stroke.tool === 'highlighter'}
						d={svgPath(stroke.points, width, height)}
						stroke={stroke.colour}
						stroke-width={stroke.width * width}
					/>
				{/each}
			</svg>
		{/if}
	{/if}
</div>

<style>
	.sheet {
		position: relative;
		flex-shrink: 0;
		background: #fff;
		color: #1d2b45;
	}
	.top-half {
		position: absolute;
		inset: 0;
		clip-path: inset(0 0 50% 0);
	}
	canvas {
		display: block;
		width: 100%;
		height: 100%;
	}
	.waiting {
		visibility: hidden;
	}
	.detail {
		position: absolute;
	}
	svg {
		position: absolute;
		inset: 0;
		width: 100%;
		height: 100%;
		pointer-events: none;
	}
	path {
		fill: none;
		stroke-linecap: round;
		stroke-linejoin: round;
	}
	.highlighter {
		opacity: 0.35;
		mix-blend-mode: multiply;
	}
	p {
		margin: 0;
		padding: 2rem;
	}
</style>
