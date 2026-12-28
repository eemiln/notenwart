// SPDX-License-Identifier: AGPL-3.0-or-later
// Writing on parts. Each stroke is on the device first and goes to the server from there, at once or when it answers
// again. If something else was written meanwhile, on another device or by another leader, both stay.
import { api, message, type Layer } from './api/index.js';
import { notify } from './dialog.svelte.js';
import * as kept from './kept.js';
import type { Unsent } from './kept.js';
import type { Pages } from './strokes.js';

const PART = '/notenwart/api/v1/parts/{part}/markings';

async function fromServer(part: string): Promise<Layer[] | undefined> {
	const { data } = await api.GET(PART, { params: { path: { part } } });
	if (data) await kept.putLayers(part, data).catch(() => {});
	return data;
}

const same = (ensemble: string | null) => (layer: Layer) => (layer.ensemble ?? null) === ensemble;

type Of = Pick<Unsent, 'part' | 'ensemble'>;

/** Sends what is not sent yet; false if the server did not take it for now. */
async function settle(of: Of): Promise<boolean> {
	for (;;) {
		const now = await kept.unsent(of);
		if (!now) return true;
		const { part, ensemble, pages, since } = now;
		const body = { pages, since };
		const { data, error, response } = ensemble
			? await api.PUT(`${PART}/{ensemble}`, { params: { path: { part, ensemble } }, body })
			: await api.PUT(PART, { params: { path: { part } }, body });
		if (data) {
			await kept.sent(now, data);
			continue;
		}
		if (response.status === 401 || response.status >= 500) return false;
		const newer = response.status === 409 ? (await fromServer(part))?.find(same(ensemble)) : undefined;
		if (newer) await kept.rebase(now, newer);
		else {
			// Not theirs to write on any more, or more than fits.
			await kept.dropUnsent(of);
			notify(message(error), 'error');
		}
	}
}

let running: Promise<unknown> = Promise.resolve();

/** One after the other: two at once would each find that the other has changed something. */
function send(of: Of): Promise<boolean> {
	const sending = running.then(() => settle(of)).catch(() => false);
	running = sending;
	return sending;
}

/** Sends everything that is not sent yet. */
export async function sendAll() {
	for (const one of await kept.allUnsent()) await send(one);
}

/** What is written on the part that is open. */
export class Markings {
	/** One's own first, then for each ensemble one sees the part through. */
	layers = $state.raw<Layer[]>([]);
	/** Whether something is only on this device, as the server did not take it. */
	waiting = $state(false);
	readonly #part: string;
	readonly #turn: string | undefined;
	/** As the server last said. */
	#server: Layer[];
	#timer: ReturnType<typeof setTimeout> | undefined;
	#writes = 0;
	#writing: Promise<unknown> = Promise.resolve();

	private constructor(part: string, turn: string | undefined, layers: Layer[]) {
		this.#part = part;
		this.#turn = turn;
		this.#server = layers;
		this.layers = layers;
	}

	/** From the server, or from this device; none if neither knows. */
	static async open(part: string): Promise<Markings> {
		const there = await fromServer(part).catch(() => undefined);
		const layers = there ?? (await kept.layers(part).catch(() => undefined)) ?? [];
		const markings = new Markings(part, await kept.note('turn').catch(() => undefined), layers);
		await markings.#show().catch(() => {});
		if (markings.waiting) void markings.#send();
		return markings;
	}

	/** Shows what is not sent yet in place of what the server has. */
	async #show() {
		const mine = (await kept.allUnsent()).filter(({ part }) => part === this.#part);
		this.layers = this.#server.map((layer) => {
			const unsent = mine.find(({ ensemble }) => same(ensemble)(layer));
			return unsent ? { ...layer, pages: unsent.pages } : layer;
		});
		this.waiting = mine.length > 0;
	}

	/** Makes `pages` what is written for an ensemble, or for oneself. */
	write(ensemble: string | null, pages: Pages) {
		const [shown, server] = [this.layers, this.#server].map((layers) => layers.find(same(ensemble)));
		if (!shown || !server) return;
		this.layers = this.layers.map((layer) => (layer === shown ? { ...layer, pages } : layer));
		const [before, base, since] = [shown.pages, server.pages, server.updated_at ?? null];
		const fresh = { part: this.#part, ensemble, pages: base, base, since };
		this.#writes += 1;
		this.#writing = this.#writing
			.then(() => kept.write(this.#turn, fresh, before, pages))
			.catch((error: unknown) => notify(String(error), 'error'));
		clearTimeout(this.#timer);
		this.#timer = setTimeout(() => void this.#send(), 1500);
	}

	async #send() {
		const writes = this.#writes;
		await this.#writing;
		for (const one of await kept.allUnsent()) if (one.part === this.#part) await send(one);
		const there = await fromServer(this.#part).catch(() => undefined);
		if (there) this.#server = there;
		// What was drawn meanwhile is sent next, and shown until then.
		if (writes === this.#writes) await this.#show();
	}

	/** Sends the rest at once: one is done, or the server may answer again. */
	flush() {
		clearTimeout(this.#timer);
		if (!this.waiting && !this.#writes) return;
		void this.#send().catch(() => {});
	}
}
