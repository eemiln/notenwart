// SPDX-License-Identifier: AGPL-3.0-or-later
// The pdf.js worker, with the polyfills loaded first (static imports run in order).
import './pdf-polyfills';
import 'pdfjs-dist/legacy/build/pdf.worker.min.mjs';
