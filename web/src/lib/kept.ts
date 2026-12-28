// SPDX-License-Identifier: AGPL-3.0-or-later
// What is kept on the device for playing without a network, in IndexedDB: whose it is, their music as last seen, the
// ensembles they chose, and the parts of these with their PDFs. All of it is one account's; `wipe` leaves nothing.
import type { MyEnsemble, Status } from './api/index.js';

/** A part as kept, without its PDF. */
export interface KeptPart {
	id: string;
	label: string;
	work: string;
	title: string;
	/** Composer and arranger. */
	by: string;
	/** When its PDF was made: another one is another PDF. */
	updated_at: string;
}

/** What is there once. */
interface Notes {
	status: Status;
	music: MyEnsemble[];
	/** The ensembles chosen, by id. */
	ensembles: string[];
	/** Whose the ensembles are, also while nothing else is kept. */
	account: string;
	/** Another one after everything was removed: what was on its way then is not kept any more. */
	turn: string;
}

// 0.1.0 had `notenwart` at the same address; crates/notenwart-web/src/last-worker.js removes it.
const NAME = 'notenwart.music';

type Store = 'notes' | 'parts' | 'files';

function open(): Promise<IDBDatabase> {
	return new Promise((resolve, reject) => {
		const request = indexedDB.open(NAME, 1);
		request.onupgradeneeded = () => {
			request.result.createObjectStore('notes');
			request.result.createObjectStore('parts', { keyPath: 'id' });
			request.result.createObjectStore('files');
		};
		request.onsuccess = () => resolve(request.result);
		request.onerror = () => reject(request.error);
	});
}

/** One transaction: all of it, or nothing. `run` may ask on in the handler of an answer. */
async function change<T>(
	mode: IDBTransactionMode,
	run: (store: (name: Store) => IDBObjectStore, give: (value: T) => void) => void
): Promise<T | undefined> {
	const db = await open();
	try {
		return await new Promise((resolve, reject) => {
			let given: T | undefined;
			const transaction = db.transaction(['notes', 'parts', 'files'], mode);
			transaction.oncomplete = () => resolve(given);
			transaction.onerror = transaction.onabort = () => reject(transaction.error);
			run(
				(name) => transaction.objectStore(name),
				(value) => (given = value)
			);
		});
	} finally {
		db.close();
	}
}

function read<T>(store: Store, key: string): Promise<T | undefined> {
	return change<T>('readonly', (at, give) => {
		const request = at(store).get(key);
		request.onsuccess = () => give(request.result);
	});
}

export function note<K extends keyof Notes>(key: K): Promise<Notes[K] | undefined> {
	return read('notes', key);
}

export async function putNote<K extends keyof Notes>(key: K, value: Notes[K]) {
	// A plain copy: IndexedDB takes no reactive state.
	const plain = JSON.parse(JSON.stringify(value)) as Notes[K];
	await change('readwrite', (at) => at('notes').put(plain, key));
}

export async function parts(): Promise<KeptPart[]> {
	const all = await change<KeptPart[]>('readonly', (at, give) => {
		const request = at('parts').getAll();
		request.onsuccess = () => give(request.result);
	});
	return all ?? [];
}

export function part(id: string): Promise<KeptPart | undefined> {
	return read('parts', id);
}

export function file(id: string): Promise<ArrayBuffer | undefined> {
	return read('files', id);
}

/** Keeps a part, unless everything was removed since `turn`. */
export async function putPart(turn: string | undefined, part: KeptPart, pdf?: ArrayBuffer) {
	await change('readwrite', (at) => {
		const now = at('notes').get('turn');
		now.onsuccess = () => {
			if (now.result !== turn) return;
			at('parts').put(part);
			if (pdf) at('files').put(pdf, part.id);
		};
	});
}

export async function removeParts(ids: string[]) {
	await change('readwrite', (at) => {
		for (const id of ids) {
			at('parts').delete(id);
			at('files').delete(id);
		}
	});
}

/** Removes everything; which ensembles whose account chose only if `all`. */
export async function wipe(all: boolean) {
	await change('readwrite', (at) => {
		at('parts').clear();
		at('files').clear();
		if (all) at('notes').clear();
		else for (const key of ['status', 'music'] satisfies (keyof Notes)[]) at('notes').delete(key);
		at('notes').put(crypto.randomUUID(), 'turn');
	});
}
