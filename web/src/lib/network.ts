// SPDX-License-Identifier: AGPL-3.0-or-later
// A network that hangs (Wi-Fi without internet, a dead DNS server) makes every request wait for the browser's own
// timeout, 15 s or more. With music stored on the device that is far too long, because the app asks the server first
// and falls back to the stored copy only after the request has failed. So: give up on a silent server after a few
// seconds, and once the network has failed, fail the next requests at once for a while instead of waiting again.

/** How long a request may take to get its first answer (headers) before the network counts as down. */
export const REQUEST_TIMEOUT_MS = 5000;
/** After a failure, later GET requests fail at once for this long (an `online` event ends it earlier). */
export const DOWN_MS = 30000;

let downUntil = 0;

/** Forgets that the network was down (the browser says it is back, or a test starts afresh). */
export function networkBack() {
	downUntil = 0;
}

if (typeof window !== 'undefined') window.addEventListener('online', networkBack);

/**
 * `fetch` for the API client. Only GET requests are watched: they are what the app falls back from; uploads and
 * changes keep the browser's own patience. The timer stops when the headers arrive, so long downloads are not cut.
 */
export async function networkFetch(request: Request): Promise<Response> {
	if (request.method !== 'GET') return fetch(request);
	if (navigator.onLine === false || Date.now() < downUntil)
		throw new TypeError('The network is down');

	const controller = new AbortController();
	const timer = setTimeout(() => controller.abort(), REQUEST_TIMEOUT_MS);
	request.signal.addEventListener('abort', () => controller.abort(), { once: true });
	try {
		return await fetch(new Request(request, { signal: controller.signal }));
	} catch (error) {
		// Aborted by the caller (leaving the page) is not a sign of a bad network.
		if (!request.signal.aborted) downUntil = Date.now() + DOWN_MS;
		throw error;
	} finally {
		clearTimeout(timer);
	}
}
