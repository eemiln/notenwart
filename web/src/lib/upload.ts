// SPDX-License-Identifier: AGPL-3.0-or-later
// Uploading a PDF with its progress, which only XMLHttpRequest tells.
import { API, headers, message, signIn, type Source } from './api/index.js';
import { t } from './i18n/index.svelte.js';
import { session } from './session.svelte.js';

/** The server did not take a file; `code` says why. */
export class RefusedUpload extends Error {
	constructor(
		message: string,
		readonly code: string
	) {
		super(message);
	}
}

export function uploadSource(work: string, file: File, onprogress: (fraction: number) => void): Promise<Source> {
	return new Promise((resolve, reject) => {
		const largest = session.status?.largest_upload ?? Infinity;
		const tooLarge = () => {
			const size = Math.floor(largest / 1024 / 1024);
			reject(new RefusedUpload(t('A file has at most {size} MB.', { size }), 'too_large'));
		};
		if (file.size > largest) return tooLarge();
		const request = new XMLHttpRequest();
		request.open('POST', `${API}/works/${work}/sources?name=${encodeURIComponent(file.name)}`);
		for (const [name, value] of Object.entries(headers)) request.setRequestHeader(name, value);
		request.setRequestHeader('content-type', 'application/pdf');
		request.responseType = 'json';
		request.upload.onprogress = (event) => {
			if (event.lengthComputable) onprogress(event.loaded / event.total);
		};
		request.onload = () => {
			if (request.status === 201) return resolve(request.response as Source);
			if (request.status === 401) signIn();
			if (request.status === 413) return tooLarge();
			reject(new RefusedUpload(message(request.response), request.response?.code ?? ''));
		};
		request.onerror = () => reject(new Error(t('The server does not answer.')));
		request.send(file);
	});
}
