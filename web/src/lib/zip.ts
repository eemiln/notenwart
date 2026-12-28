// SPDX-License-Identifier: AGPL-3.0-or-later
// Reading a ZIP in the browser, which unpacks "deflate" by itself. A file is read when it is asked for, not before: a
// library as one ZIP is larger than what fits in memory, and only its PDFs are of use.

/** A file in a ZIP; `read` unpacks it. */
export interface Zipped {
	path: string;
	size: number;
	read: () => Promise<Blob>;
}

/** What the upper half of the bytes means in names written without saying that they are UTF-8 (code page 437). */
export const CP437 =
	'ÇüéâäàåçêëèïîìÄÅÉæÆôöòûùÿÖÜ¢£¥₧ƒáíóúñÑªº¿⌐¬½¼¡«»░▒▓│┤╡╢╖╕╣║╗╝╜╛┐└┴┬├─┼╞╟╚╔╩╦╠═╬╧╨╤╥╙╘╒╓╫╪┘┌█▄▌▐▀αßΓπΣσµτΦΘΩδ∞φε∩≡±≥≤⌠⌡÷≈°∙·√ⁿ²■\u00a0';

/** A name in a ZIP. Many programs write UTF-8 without saying so; what is none is read as the old code page. */
export function nameOf(bytes: Uint8Array): string {
	try {
		return new TextDecoder('utf-8', { fatal: true }).decode(bytes).normalize('NFC');
	} catch {
		return [...bytes].map((b) => (b < 0x80 ? String.fromCharCode(b) : CP437[b - 0x80])).join('');
	}
}

const END = 0x06054b50;
const END64 = 0x06064b50;
const LOCATOR64 = 0x07064b50;
const LISTED = 0x02014b50;
const LOCAL = 0x04034b50;
const FULL = 0xffffffff;

async function view(zip: Blob, start: number, length: number): Promise<DataView> {
	const bytes = await zip.slice(start, start + length).arrayBuffer();
	if (start < 0 || bytes.byteLength < length) throw new Error('the ZIP is damaged');
	return new DataView(bytes);
}

/** The files in a ZIP, without folders. Fails if it is none. */
export async function readZip(zip: Blob): Promise<Zipped[]> {
	const { start, length } = await directory(zip);
	const list = await view(zip, start, length);
	const files: Zipped[] = [];
	for (let at = 0; at + 46 <= length && list.getUint32(at, true) === LISTED; ) {
		const [names, extras, comments] = [28, 30, 32].map((n) => list.getUint16(at + n, true)) as [number, number, number];
		const path = nameOf(new Uint8Array(list.buffer, at + 46, names));
		const entry = {
			flags: list.getUint16(at + 8, true),
			method: list.getUint16(at + 10, true),
			packed: list.getUint32(at + 20, true),
			size: list.getUint32(at + 24, true),
			start: list.getUint32(at + 42, true)
		};
		// Sizes and places that do not fit are in an extra field, in this order.
		for (let extra = at + 46 + names; extra + 4 <= at + 46 + names + extras; ) {
			const [id, long] = [list.getUint16(extra, true), list.getUint16(extra + 2, true)];
			if (id === 1) {
				let next = extra + 4;
				for (const field of ['size', 'packed', 'start'] as const) {
					if (entry[field] !== FULL) continue;
					entry[field] = Number(list.getBigUint64(next, true));
					next += 8;
				}
			}
			extra += 4 + long;
		}
		if (!path.endsWith('/')) files.push({ path, size: entry.size, read: () => unpack(zip, entry) });
		at += 46 + names + extras + comments;
	}
	return files;
}

/** Where the list of files is. */
async function directory(zip: Blob): Promise<{ start: number; length: number }> {
	// It is said at the end, before a comment of at most 64 KiB.
	const tail = Math.min(zip.size, 22 + 0xffff);
	const end = await view(zip, zip.size - tail, tail);
	let at = tail - 22;
	while (at >= 0 && end.getUint32(at, true) !== END) at--;
	if (at < 0) throw new Error('this is no ZIP');
	const [length, start] = [end.getUint32(at + 12, true), end.getUint32(at + 16, true)];
	if (start !== FULL && length !== FULL) return { start, length };
	const locator = await view(zip, zip.size - tail + at - 20, 20);
	if (locator.getUint32(0, true) !== LOCATOR64) throw new Error('the ZIP is damaged');
	const large = await view(zip, Number(locator.getBigUint64(8, true)), 56);
	if (large.getUint32(0, true) !== END64) throw new Error('the ZIP is damaged');
	return { start: Number(large.getBigUint64(48, true)), length: Number(large.getBigUint64(40, true)) };
}

async function unpack(
	zip: Blob,
	entry: { flags: number; method: number; packed: number; size: number; start: number }
): Promise<Blob> {
	if (entry.flags & 1) throw new Error('the ZIP has a password');
	const local = await view(zip, entry.start, 30);
	if (local.getUint32(0, true) !== LOCAL) throw new Error('the ZIP is damaged');
	const start = entry.start + 30 + local.getUint16(26, true) + local.getUint16(28, true);
	const packed = zip.slice(start, start + entry.packed);
	if (entry.method === 0) return packed;
	if (entry.method !== 8) throw new Error('the ZIP is packed in a way browsers do not unpack');
	// Not more than was said, however far it would unpack.
	const chunks: BlobPart[] = [];
	let size = 0;
	const reader = packed.stream().pipeThrough(new DecompressionStream('deflate-raw')).getReader();
	for (let next = await reader.read(); !next.done; next = await reader.read()) {
		size += next.value.length;
		if (size > entry.size) {
			await reader.cancel();
			throw new Error('the ZIP is damaged');
		}
		chunks.push(next.value as BlobPart);
	}
	return new Blob(chunks);
}
