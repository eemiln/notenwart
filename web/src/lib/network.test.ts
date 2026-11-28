// SPDX-License-Identifier: AGPL-3.0-or-later
import { afterEach, beforeEach, expect, it, vi } from 'vitest';
import { DOWN_MS, REQUEST_TIMEOUT_MS, networkBack, networkFetch } from './network.js';

const get = () => new Request('http://x.test/api/my/music');

beforeEach(() => {
	vi.useFakeTimers();
	networkBack();
});
afterEach(() => {
	vi.useRealTimers();
	vi.unstubAllGlobals();
});

it('gives up on a server that never answers, then fails at once for a while', async () => {
	const fetchMock = vi.fn(
		(request: Request) =>
			new Promise<Response>((_, reject) =>
				request.signal.addEventListener('abort', () => reject(new DOMException('x', 'AbortError')))
			)
	);
	vi.stubGlobal('fetch', fetchMock);

	const first = networkFetch(get());
	const failed = expect(first).rejects.toBeDefined();
	await vi.advanceTimersByTimeAsync(REQUEST_TIMEOUT_MS);
	await failed;
	expect(fetchMock).toHaveBeenCalledTimes(1);

	// Down: the next request fails without touching the network.
	await expect(networkFetch(get())).rejects.toThrow('down');
	expect(fetchMock).toHaveBeenCalledTimes(1);

	// After the pause it tries again.
	await vi.advanceTimersByTimeAsync(DOWN_MS + 1);
	const again = expect(networkFetch(get())).rejects.toBeDefined();
	await vi.advanceTimersByTimeAsync(REQUEST_TIMEOUT_MS);
	await again;
	expect(fetchMock).toHaveBeenCalledTimes(2);
});

it('passes answers through and ignores changes', async () => {
	const fetchMock = vi.fn(async () => new Response('{}'));
	vi.stubGlobal('fetch', fetchMock);
	expect((await networkFetch(get())).status).toBe(200);
	await networkFetch(new Request('http://x.test/api/x', { method: 'POST', body: '{}' }));
	expect(fetchMock).toHaveBeenCalledTimes(2);
});

it('fails at once when the browser knows it is offline', async () => {
	const fetchMock = vi.fn(async () => new Response('{}'));
	vi.stubGlobal('fetch', fetchMock);
	vi.stubGlobal('navigator', { onLine: false });
	await expect(networkFetch(get())).rejects.toThrow('down');
	expect(fetchMock).not.toHaveBeenCalled();
});
