// SPDX-License-Identifier: AGPL-3.0-or-later
import { readFileSync, readdirSync, statSync } from 'node:fs';
import { join } from 'node:path';
import { beforeEach, expect, it } from 'vitest';
import { de } from './de.js';
import { pl } from './pl.js';
import { i18n, plural, t } from './index.svelte.js';

/** Every literal key passed to t() or plural() in the UI source. */
function usedKeys(dir = 'src'): string[] {
	const keys = new Set<string>();
	for (const name of readdirSync(dir)) {
		const path = join(dir, name);
		if (statSync(path).isDirectory()) {
			if (name !== 'i18n') usedKeys(path).forEach((k) => keys.add(k));
			continue;
		}
		if (!/\.(svelte|ts)$/.test(name) || name.endsWith('.test.ts') || name === 'schema.d.ts')
			continue;
		const source = readFileSync(path, 'utf8');
		const literal = String.raw`(['"])((?:\\.|(?!\1).)*)\1`;
		for (const m of source.matchAll(new RegExp(String.raw`\bt\(\s*` + literal, 'g')))
			keys.add(m[2]);
		for (const m of source.matchAll(
			new RegExp(
				String.raw`\bplural\(\s*[^,]+,\s*` +
					literal +
					String.raw`\s*,\s*(['"])((?:\\.|(?!\3).)*)\3`,
				'g'
			)
		)) {
			keys.add(m[2]);
			keys.add(m[4]);
		}
	}
	return [...keys].map((k) => k.replace(/\\'/g, "'"));
}

beforeEach(() => {
	i18n.locale = 'en';
});

it('has a German translation for every UI string', () => {
	const keys = usedKeys();
	expect(keys.length).toBeGreaterThan(150);
	const missing = keys.filter((key) => !(key in de));
	expect(missing).toEqual([]);
});

it('has a Polish translation for every UI string', () => {
	const missing = usedKeys().filter((key) => !(key in pl));
	expect(missing).toEqual([]);
});

it('keeps the placeholders in the Polish translations', () => {
	const names = (s: string) => [...s.matchAll(/\{(\w+)\}/g)].map((m) => m[1]).sort();
	const broken = Object.entries(pl).filter(
		([en, translated]) => names(en).join() !== names(translated).join()
	);
	expect(broken).toEqual([]);
});

it('keeps the placeholders in translations', () => {
	const names = (s: string) => [...s.matchAll(/\{(\w+)\}/g)].map((m) => m[1]).sort();
	const broken = Object.entries(de).filter(
		([en, translated]) => names(en).join() !== names(translated).join()
	);
	expect(broken).toEqual([]);
});

it('translates and fills in placeholders', () => {
	expect(t('Invitation for {name}', { name: 'Anna' })).toBe('Invitation for Anna');
	i18n.locale = 'de';
	expect(t('Invitation for {name}', { name: 'Anna' })).toBe('Einladung für Anna');
	expect(t('Not translated anywhere')).toBe('Not translated anywhere');
	expect(plural(1, '{n} part', '{n} parts')).toBe('1 Stimme');
	expect(plural(3, '{n} part', '{n} parts')).toBe('3 Stimmen');
});

/** The value of a Rust string literal: \n, \", \\, \u{…}, and a backslash at the end of a line (which skips the indent). */
export function rustString(literal: string): string {
	return literal.replace(
		/\\(?:(\r?\n[ \t\r\n]*)|u\{([0-9a-fA-F]+)\}|(.))/gs,
		(_, skip: string | undefined, hex: string | undefined, char: string | undefined) => {
			if (skip !== undefined) return '';
			if (hex !== undefined) return String.fromCodePoint(parseInt(hex, 16));
			return { n: '\n', r: '\r', t: '\t', '0': '\0' }[char as string] ?? (char as string);
		}
	);
}

/** The English texts the server's code passes to `.tr("…")` and `.plural(n, "one", "other")`, and the plurals' second texts. */
function serverTexts(dir = '../crates'): { texts: Set<string>; plurals: Set<string> } {
	const texts = new Set<string>();
	const plurals = new Set<string>();
	for (const name of readdirSync(dir)) {
		const path = join(dir, name);
		if (statSync(path).isDirectory()) {
			if (name === 'tests' || name === 'target') continue;
			const inner = serverTexts(path);
			inner.texts.forEach((k) => texts.add(k));
			inner.plurals.forEach((k) => plurals.add(k));
			continue;
		}
		if (!name.endsWith('.rs')) continue;
		// Only the server's own code: not the comments (which show `.tr("…")`) and not the unit tests after it.
		const source = readFileSync(path, 'utf8')
			.split('#[cfg(test)]')[0]
			.replace(/^\s*\/\/.*$/gm, '');
		const literal = String.raw`"((?:\\.|[^"\\])*)"`;
		for (const m of source.matchAll(new RegExp(String.raw`\.tr\(\s*` + literal, 'gs')))
			texts.add(rustString(m[1]));
		for (const m of source.matchAll(
			new RegExp(String.raw`\.plural\(\s*[^,]+,\s*` + literal + String.raw`\s*,\s*` + literal, 'gs')
		)) {
			texts.add(rustString(m[1]));
			texts.add(rustString(m[2]));
			plurals.add(rustString(m[2]));
		}
	}
	return { texts, plurals };
}

it('reads Rust string literals', () => {
	expect(rustString('a\\nb \\"q\\" \\\\ \\u{201c}')).toBe('a\nb "q" \\ \u201c');
	expect(rustString('one \\\n        two')).toBe('one two');
});

it('has a German and a Polish text for every email text of the server', () => {
	const { texts, plurals } = serverTexts();
	expect(texts.size).toBeGreaterThan(15);
	expect([...texts].filter((k) => !(k in de))).toEqual([]);
	expect([...texts].filter((k) => !(k in pl))).toEqual([]);
	// Polish has a third form (2–4, 22–24 …); German and English only one and other.
	expect([...plurals].filter((k) => !(`${k}|few` in pl))).toEqual([]);
});
