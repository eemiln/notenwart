// SPDX-License-Identifier: AGPL-3.0-or-later
// Uploading a PDF with its progress, which only XMLHttpRequest tells.
import { API, headers, message, signIn, type Source } from './api/index.js';
import { t } from './i18n/index.svelte.js';

/** The largest file the server takes. */
const LARGEST = 200 * 1024 * 1024;

export function uploadSource(work: string, file: File, onprogress: (fraction: number) => void): Promise<Source> {
	return new Promise((resolve, reject) => {
		const tooLarge = () => reject(new Error(t('A file has at most 200 MB.')));
		if (file.size > LARGEST) return tooLarge();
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
			reject(new Error(message(request.response)));
		};
		request.onerror = () => reject(new Error(t('The server does not answer.')));
		request.send(file);
	});
}
