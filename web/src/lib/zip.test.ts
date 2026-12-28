// SPDX-License-Identifier: AGPL-3.0-or-later
import { describe, expect, it } from 'vitest';
import { CP437, nameOf, readZip } from './zip.js';

const utf8 = (text: string) => new TextEncoder().encode(text);

/** A ZIP of these files; `large` writes sizes and places the way that archives over 4 GB have them. */
async function zip(
	files: { name: Uint8Array; text: string; deflate?: boolean; says?: number; flags?: number }[],
	large = false
): Promise<Blob> {
	const parts: Uint8Array[] = [];
	const list: Uint8Array[] = [];
	const sum = (all: Uint8Array[]) => all.reduce((n, part) => n + part.length, 0);
	for (const { name, text, deflate, says, flags } of files) {
		const raw = utf8(text);
		const packed = deflate
			? new Uint8Array(
					await new Response(
						new Blob([raw]).stream().pipeThrough(new CompressionStream('deflate-raw'))
					).arrayBuffer()
				)
			: raw;
		const start = sum(parts);
		const local = new DataView(new ArrayBuffer(30));
		local.setUint32(0, 0x04034b50, true);
		local.setUint16(26, name.length, true);
		parts.push(new Uint8Array(local.buffer), name, packed);
		const extra = new DataView(new ArrayBuffer(large ? 28 : 0));
		const entry = new DataView(new ArrayBuffer(46));
		entry.setUint32(0, 0x02014b50, true);
		entry.setUint16(8, flags ?? 0, true);
		entry.setUint16(10, deflate ? 8 : 0, true);
		entry.setUint16(28, name.length, true);
		entry.setUint16(30, extra.byteLength, true);
		const size = says ?? raw.length;
		if (large) {
			extra.setUint16(0, 1, true);
			extra.setUint16(2, 24, true);
			[size, packed.length, start].forEach((n, i) => extra.setBigUint64(4 + 8 * i, BigInt(n), true));
		}
		entry.setUint32(20, large ? 0xffffffff : packed.length, true);
		entry.setUint32(24, large ? 0xffffffff : size, true);
		entry.setUint32(42, large ? 0xffffffff : start, true);
		list.push(new Uint8Array(entry.buffer), name, new Uint8Array(extra.buffer));
	}
	const [start, length] = [sum(parts), sum(list)];
	const ends: Uint8Array[] = [];
	if (large) {
		const end = new DataView(new ArrayBuffer(56));
		end.setUint32(0, 0x06064b50, true);
		end.setBigUint64(40, BigInt(length), true);
		end.setBigUint64(48, BigInt(start), true);
		const locator = new DataView(new ArrayBuffer(20));
		locator.setUint32(0, 0x07064b50, true);
		locator.setBigUint64(8, BigInt(start + length), true);
		ends.push(new Uint8Array(end.buffer), new Uint8Array(locator.buffer));
	}
	const end = new DataView(new ArrayBuffer(22));
	end.setUint32(0, 0x06054b50, true);
	end.setUint32(12, large ? 0xffffffff : length, true);
	end.setUint32(16, large ? 0xffffffff : start, true);
	end.setUint16(20, 7, true);
	return new Blob([...parts, ...list, ...ends, new Uint8Array(end.buffer), 'comment'] as BlobPart[]);
}

describe('readZip', () => {
	const files = [
		{ name: utf8('Noten/'), text: '' },
		{ name: utf8('Noten/Flöte 1.pdf'), text: 'one '.repeat(5000), deflate: true },
		{ name: utf8('Noten/Tuba.pdf'), text: 'two' }
	];

	it.each([false, true])('lists and unpacks files (over 4 GB: %s)', async (large) => {
		const read = await readZip(await zip(files, large));
		expect(read.map((f) => [f.path, f.size])).toEqual([
			['Noten/Flöte 1.pdf', 20000],
			['Noten/Tuba.pdf', 3]
		]);
		expect(await (await read[0]!.read()).text()).toBe('one '.repeat(5000));
		expect(await (await read[1]!.read()).text()).toBe('two');
	});

	it('refuses what is none, what lies about its size and what has a password', async () => {
		await expect(readZip(new Blob(['no ZIP at all, but long enough to be one']))).rejects.toThrow('no ZIP');
		await expect(readZip(new Blob([]))).rejects.toThrow();
		const [bomb] = await readZip(await zip([{ ...files[1]!, says: 100 }]));
		await expect(bomb!.read()).rejects.toThrow('damaged');
		const [locked] = await readZip(await zip([{ ...files[2]!, flags: 1 }]));
		await expect(locked!.read()).rejects.toThrow('password');
	});
});

it('reads names with and without UTF-8', () => {
	expect(CP437).toHaveLength(128);
	expect(nameOf(utf8('Flo\u0308te.pdf'))).toBe('Flöte.pdf');
	expect(nameOf(new Uint8Array([0x46, 0x6c, 0x94, 0x74, 0x65]))).toBe('Flöte');
	expect(nameOf(new Uint8Array([0x8e, 0x99, 0x9a, 0x84, 0x81, 0xe1]))).toBe('ÄÖÜäüß');
});
