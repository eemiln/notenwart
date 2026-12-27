// SPDX-License-Identifier: AGPL-3.0-or-later
// The web app is built into the crate notenwart-web, which has it in the binary, and is at /notenwart/ there. In
// development `pnpm dev` serves it and passes everything else on to a `notenwart serve` – where NOTENWART_SERVER says, or
// at http://127.0.0.1:18080 –, so that signing in works too: open http://notenwart.localhost:5173/notenwart/, as the
// server knows itself by its name.
import { svelte } from '@sveltejs/vite-plugin-svelte';
import { defineConfig } from 'vite';

const target = process.env.NOTENWART_SERVER ?? 'http://127.0.0.1:18080';

export default defineConfig({
	base: '/notenwart/',
	plugins: [svelte()],
	build: { outDir: '../crates/notenwart-web/web', emptyOutDir: true, assetsInlineLimit: 0 },
	// The browser's Host header is passed on as it is: the server refuses changes whose Origin is another host.
	server: { proxy: { '^/(notenwart/api|v1|login|app|aktujo)(/|$)': { target } } }
});
