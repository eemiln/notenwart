// SPDX-License-Identifier: AGPL-3.0-or-later
// Draws the pages of one PDF, apart from the page that shows them: crates/notenwart-wasm, which has the bytes for as
// long as this worker lives. Whatever goes wrong in there ends the worker; lib/pdf.ts starts another.
import packed from './pdf.wasm.gz?url';

/** Which pixels of a page (from 0) to draw, at `scale` pixels for a point. */
export interface Region {
	page: number;
	scale: number;
	x: number;
	y: number;
	width: number;
	height: number;
}

export type Asked = { file: ArrayBuffer } | { region: Region };
export type Answer = { sizes: [number, number][] | null } | { bitmap: ImageBitmap };

interface Drawing {
	memory: WebAssembly.Memory;
	pdf_room(bytes: number): number;
	pdf_open(): number;
	pdf_page_width(page: number): number;
	pdf_page_height(page: number): number;
	pdf_draw(page: number, scale: number, x: number, y: number, width: number, height: number): number;
	pdf_picture(): number;
}

let drawing: Drawing | undefined;

async function start(): Promise<Drawing> {
	const response = await fetch(packed);
	if (!response.ok || !response.body) throw new Error('no reader of PDFs');
	const bytes = await new Response(response.body.pipeThrough(new DecompressionStream('gzip'))).arrayBuffer();
	return (await WebAssembly.instantiate(bytes)).instance.exports as unknown as Drawing;
}

/** The size of each page in points; null if this is no PDF that can be read. */
async function open(file: ArrayBuffer): Promise<Answer> {
	drawing = await start();
	const room = drawing.pdf_room(file.byteLength);
	new Uint8Array(drawing.memory.buffer, room, file.byteLength).set(new Uint8Array(file));
	const pages = drawing.pdf_open();
	if (pages < 1) return { sizes: null };
	const { pdf_page_width: width, pdf_page_height: height } = drawing;
	return { sizes: Array.from({ length: pages }, (_, page) => [width(page), height(page)]) };
}

async function draw({ page, scale, x, y, width, height }: Region): Promise<Answer> {
	if (!drawing || drawing.pdf_draw(page, scale, x, y, width, height) !== 0) throw new Error('nothing to draw');
	const pixels = new Uint8ClampedArray(drawing.memory.buffer as ArrayBuffer, drawing.pdf_picture(), width * height * 4);
	return { bitmap: await createImageBitmap(new ImageData(pixels, width, height)) };
}

// One question after the other: lib/pdf.ts waits for each answer. An error reaches it as the worker's own.
self.onmessage = async ({ data }: MessageEvent<Asked>) => {
	try {
		const answer = 'file' in data ? await open(data.file) : await draw(data.region);
		self.postMessage(answer, { transfer: 'bitmap' in answer ? [answer.bitmap] : [] });
	} catch (error) {
		setTimeout(() => {
			throw error;
		});
	}
};
