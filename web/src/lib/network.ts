// SPDX-License-Identifier: AGPL-3.0-or-later
// A network that hangs (Wi-Fi without internet, a dead DNS server) makes every request wait for the browser's own
// timeout, 15 s or more. With music stored on the device that is far too long, because the app asks the server first
// and falls back to the stored copy only after the request has failed.
//
// So the app keeps one fact: is the network down? The first request that gets no answer within a few seconds
// (normally the sign-in check at start) sets it; from then on requests fail at once, without asking the network again
// at every tap. A quiet probe in the background finds out when the network is back.

/** How long a request may take to get its first answer (headers) before the network counts as down. */
export const REQUEST_TIMEOUT_MS = 5000;
/** While the network is down, how often the background probe asks the server whether it is back. */
export const PROBE_EVERY_MS = 20000;

let down = false;
let probeTimer: ReturnType<typeof setTimeout> | undefined;

/** Whether the app currently treats the network as down (no request is tried). */
export function networkIsDown(): boolean {
	return down;
}

/** The network is back (or a test starts afresh): requests are tried again. */
export function networkBack() {
	down = false;
	clearTimeout(probeTimer);
	probeTimer = undefined;
}

function scheduleProbe(delay = PROBE_EVERY_MS) {
	if (probeTimer !== undefined) return;
	probeTimer = setTimeout(probe, delay);
}

function markDown() {
	down = true;
	scheduleProbe();
}

/** `fetch` that gives up after the timeout; the timer stops when the headers arrive, so downloads are not cut. */
async function fetchWithTimeout(input: Request | string, signal?: AbortSignal): Promise<Response> {
	const controller = new AbortController();
	const timer = setTimeout(() => controller.abort(), REQUEST_TIMEOUT_MS);
	signal?.addEventListener('abort', () => controller.abort(), { once: true });
	try {
		return await fetch(
			typeof input === 'string' ? input : new Request(input, { signal: controller.signal }),
			{
				signal: controller.signal,
				cache: 'no-store'
			}
		);
	} finally {
		clearTimeout(timer);
	}
}

/** Any answer from the server, even a refusal, means the network works. */
async function probe() {
	probeTimer = undefined;
	try {
		await fetchWithTimeout('/api/auth/status');
		networkBack();
	} catch {
		scheduleProbe();
	}
}

/** Look now, instead of waiting for the next round. */
function probeSoon() {
	if (!down) return;
	clearTimeout(probeTimer);
	probeTimer = undefined;
	void probe();
}

if (typeof window !== 'undefined') {
	window.addEventListener('online', probeSoon);
	window.document.addEventListener('visibilitychange', () => {
		if (window.document.visibilityState === 'visible') probeSoon();
	});
}

/**
 * `fetch` for the API client. Only GET requests are watched: they are what the app falls back from; uploads and
 * changes keep the browser's own patience.
 */
export async function networkFetch(request: Request): Promise<Response> {
	if (request.method !== 'GET') return fetch(request);
	if (down || navigator.onLine === false) throw new TypeError('The network is down');
	try {
		return await fetchWithTimeout(request, request.signal);
	} catch (error) {
		// Aborted by the caller (leaving the page) is not a sign of a bad network.
		if (!request.signal.aborted) markDown();
		throw error;
	}
}
