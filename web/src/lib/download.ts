// SPDX-License-Identifier: AGPL-3.0-or-later

/** Lets the browser save `content` as a file. */
export function download(name: string, content: string, type = 'text/csv;charset=utf-8') {
	save(name, new Blob([content], { type }));
}

export function save(name: string, file: Blob) {
	const url = URL.createObjectURL(file);
	const link = document.createElement('a');
	link.href = url;
	link.download = name;
	link.click();
	URL.revokeObjectURL(url);
}
