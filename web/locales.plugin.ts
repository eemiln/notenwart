// SPDX-License-Identifier: AGPL-3.0-or-later
// The server writes its emails in the same languages as the web app and takes the translations from the same files:
// de.ts and pl.ts become dist/locales/de.json and pl.json, which the notenwart binary embeds with the app. The keys
// are the English texts written in the server's code (`texts.tr("…")`); i18n.test.ts checks that each has one.
// The files are written after the build, outside the bundle: the service worker does not cache them, and a change of
// an email text does not make browsers fetch the app again.
import { mkdir, writeFile } from 'node:fs/promises';
import { join } from 'node:path';
import type { Plugin } from 'vite';
import { de } from './src/lib/i18n/de.js';
import { pl } from './src/lib/i18n/pl.js';

export const SERVER_LOCALES: Record<string, Record<string, string>> = { de, pl };

export function serverLocales(): Plugin {
	let outDir = '';
	return {
		name: 'notenwart:server-locales',
		apply: 'build',
		configResolved(config) {
			outDir = join(config.root, config.build.outDir, 'locales');
		},
		async writeBundle() {
			await mkdir(outDir, { recursive: true });
			for (const [name, dictionary] of Object.entries(SERVER_LOCALES)) {
				await writeFile(join(outDir, `${name}.json`), JSON.stringify(dictionary));
			}
		}
	};
}
