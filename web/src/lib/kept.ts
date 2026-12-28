// SPDX-License-Identifier: AGPL-3.0-or-later
// What is kept on the device for playing without a network, in IndexedDB: whose it is, their music as last seen, the
// ensembles they chose, the parts of these with their PDFs and what is written on them, and what they wrote that the
// server does not have yet. All of it is one account's; `wipe` leaves nothing.
import type { Layer, MyEnsemble, Status } from './api/index.js';
import { merge, type Pages } from './strokes.js';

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
	/** When something was last written on it, for each ensemble: other words are other markings. */
	marked: string;
}

/** What someone wrote and the server does not have yet. */
export interface Unsent {
	part: string;
	/** For whom; null for themselves. */
	ensemble: string | null;
	pages: Pages;
	/** What it was written on, and since when that was there. */
	base: Pages;
	since: string | null;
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

const STORES = ['notes', 'parts', 'files', 'layers', 'unsent'] as const;
type Store = (typeof STORES)[number];

function open(): Promise<IDBDatabase> {
	return new Promise((resolve, reject) => {
		const request = indexedDB.open(NAME, 1);
		request.onupgradeneeded = () => {
			request.result.createObjectStore('notes');
			request.result.createObjectStore('parts', { keyPath: 'id' });
			request.result.createObjectStore('files');
			request.result.createObjectStore('layers');
			request.result.createObjectStore('unsent');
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
			const transaction = db.transaction(STORES, mode);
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

/** What is written on a part. */
export function layers(part: string): Promise<Layer[] | undefined> {
	return read('layers', part);
}

/** Keeps a part, unless everything was removed since `turn`. */
export async function putPart(turn: string | undefined, part: KeptPart, pdf?: ArrayBuffer, layers?: Layer[]) {
	await change('readwrite', (at) => {
		const now = at('notes').get('turn');
		now.onsuccess = () => {
			if (now.result !== turn) return;
			at('parts').put(part);
			if (pdf) at('files').put(pdf, part.id);
			if (layers) at('layers').put(layers, part.id);
		};
	});
}

/** Keeps what is written on a part, if the part is kept. */
export async function putLayers(part: string, layers: Layer[]) {
	await change('readwrite', (at) => {
		const there = at('parts').getKey(part);
		there.onsuccess = () => {
			if (there.result !== undefined) at('layers').put(layers, part);
		};
	});
}

const keyOf = ({ part, ensemble }: Pick<Unsent, 'part' | 'ensemble'>) => (ensemble ? `${part} ${ensemble}` : part);

export async function allUnsent(): Promise<Unsent[]> {
	const all = await change<Unsent[]>('readonly', (at, give) => {
		const request = at('unsent').getAll();
		request.onsuccess = () => give(request.result);
	});
	return all ?? [];
}

export function unsent(of: Pick<Unsent, 'part' | 'ensemble'>): Promise<Unsent | undefined> {
	return read('unsent', keyOf(of));
}

/** Changes what is not sent yet, in one go; undefined removes it. */
async function changeUnsent(
	of: Pick<Unsent, 'part' | 'ensemble'>,
	turn: string | undefined | null,
	how: (now: Unsent | undefined) => Unsent | undefined
) {
	await change('readwrite', (at) => {
		const [is, now] = [at('notes').get('turn'), at('unsent').get(keyOf(of))];
		now.onsuccess = () => {
			if (turn !== null && is.result !== turn) return;
			const next = how(now.result);
			if (next) at('unsent').put(next, keyOf(of));
			else at('unsent').delete(keyOf(of));
		};
	});
}

/** Adds what changed from `before` to `after`; `fresh` is what to begin with if everything was sent. */
export function write(turn: string | undefined, fresh: Unsent, before: Pages, after: Pages) {
	return changeUnsent(fresh, turn, (now) => {
		const there = now ?? fresh;
		return { ...there, pages: merge(before, after, there.pages) };
	});
}

/** The server has what `was` says, as `layer`; what was written meanwhile stays to be sent. */
export function sent(was: Unsent, layer: Layer) {
	return changeUnsent(was, null, (now) => {
		if (!now || JSON.stringify(now.pages) === JSON.stringify(was.pages)) return undefined;
		return { ...now, base: layer.pages, since: layer.updated_at ?? null };
	});
}

/** The server has something newer: what is not sent yet is done to that. */
export function rebase(was: Unsent, layer: Layer) {
	return changeUnsent(
		was,
		null,
		(now) =>
			now && {
				...now,
				pages: merge(now.base, now.pages, layer.pages),
				base: layer.pages,
				since: layer.updated_at ?? null
			}
	);
}

export function dropUnsent(of: Pick<Unsent, 'part' | 'ensemble'>) {
	return changeUnsent(of, null, () => undefined);
}

export async function removeParts(ids: string[]) {
	await change('readwrite', (at) => {
		for (const id of ids) {
			at('parts').delete(id);
			at('files').delete(id);
			at('layers').delete(id);
		}
	});
}

/** Removes everything; which ensembles whose account chose, and what they wrote and is not sent, only if `all`. */
export async function wipe(all: boolean) {
	await change('readwrite', (at) => {
		at('parts').clear();
		at('files').clear();
		at('layers').clear();
		if (all) {
			at('notes').clear();
			at('unsent').clear();
		} else for (const key of ['status', 'music'] satisfies (keyof Notes)[]) at('notes').delete(key);
		at('notes').put(crypto.randomUUID(), 'turn');
	});
}
