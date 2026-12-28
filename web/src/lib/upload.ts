// SPDX-License-Identifier: AGPL-3.0-or-later
// Uploading files with their progress, which only XMLHttpRequest tells.
import { API, headers, message, signIn, type AboutRecording, type Recording, type Source } from './api/index.js';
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

type Progress = (fraction: number) => void;

export function uploadSource(work: string, file: File, onprogress: Progress): Promise<Source> {
	const query = new URLSearchParams({ name: file.name });
	return upload(`/works/${work}/sources?${query}`, 'application/pdf', file, onprogress);
}

export function uploadRecording(work: string, file: File, about: AboutRecording, onprogress: Progress) {
	const known = Object.entries(about).filter(([, value]) => value != null);
	const query = new URLSearchParams([['name', file.name], ...known.map(([key, value]) => [key, String(value)])]);
	return upload<Recording>(`/works/${work}/recordings?${query}`, 'application/octet-stream', file, onprogress);
}

function upload<T>(path: string, type: string, file: File, onprogress: Progress): Promise<T> {
	return new Promise((resolve, reject) => {
		const largest = session.status?.largest_upload ?? Infinity;
		const tooLarge = () => {
			const size = Math.floor(largest / 1024 / 1024);
			reject(new RefusedUpload(t('A file has at most {size} MB.', { size }), 'too_large'));
		};
		if (file.size > largest) return tooLarge();
		const request = new XMLHttpRequest();
		request.open('POST', API + path);
		for (const [name, value] of Object.entries(headers)) request.setRequestHeader(name, value);
		request.setRequestHeader('content-type', type);
		request.responseType = 'json';
		request.upload.onprogress = (event) => {
			if (event.lengthComputable) onprogress(event.loaded / event.total);
		};
		request.onload = () => {
			if (request.status === 201) return resolve(request.response as T);
			if (request.status === 401) signIn();
			if (request.status === 413) return tooLarge();
			reject(new RefusedUpload(message(request.response), request.response?.code ?? ''));
		};
		request.onerror = () => reject(new Error(t('The server does not answer.')));
		request.send(file);
	});
}
