#!/bin/sh
# SPDX-License-Identifier: AGPL-3.0-or-later
# Builds what draws PDFs in the browser (crates/notenwart-wasm) into the web app: web/src/lib/pdf.wasm.gz, git-ignored.
# `pnpm build` and `pnpm dev` need it. Takes the target wasm32-unknown-unknown, which rust-toolchain.toml names.
set -eu
cd "$(dirname "$0")/.."
# Vectors of 128 bits: every browser since 2023 has them. A bound to the memory: a file cannot take more.
RUSTFLAGS="-C target-feature=+simd128 -C link-arg=--max-memory=1073741824 -C strip=symbols" \
	cargo build --locked --profile wasm --target wasm32-unknown-unknown -p notenwart-wasm
built="${CARGO_TARGET_DIR:-target}/wasm32-unknown-unknown/wasm/notenwart_wasm.wasm"
# Packed, since the server packs nothing: 1.9 MB instead of 4.6. The browser unpacks it (web/src/lib/pdf-worker.ts).
gzip -9nc "$built" > web/src/lib/pdf.wasm.gz
ls -l web/src/lib/pdf.wasm.gz
