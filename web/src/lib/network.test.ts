// SPDX-License-Identifier: AGPL-3.0-or-later
import { afterEach, beforeEach, expect, it, vi } from 'vitest';
import {
	PROBE_EVERY_MS,
	REQUEST_TIMEOUT_MS,
	networkBack,
	networkFetch,
	networkIsDown
} from './network.js';

const get = () => new Request('http://x.test/api/my/music');

/** A server that never answers: the request ends only when it is aborted. */
const silent = () =>
	vi.fn(
		(input: Request | string, init?: RequestInit) =>
			new Promise<Response>((_, reject) => {
				const signal = init?.signal ?? (input as Request).signal;
				signal.addEventListener('abort', () => reject(new DOMException('x', 'AbortError')));
			})
	);

beforeEach(() => {
	vi.useFakeTimers();
	networkBack();
});
afterEach(() => {
	networkBack();
	vi.useRealTimers();
	vi.unstubAllGlobals();
});

it('learns once that the network is down, then does not ask again at every tap', async () => {
	const fetchMock = silent();
	vi.stubGlobal('fetch', fetchMock);

	const first = expect(networkFetch(get())).rejects.toBeDefined();
	await vi.advanceTimersByTimeAsync(REQUEST_TIMEOUT_MS);
	await first;
	expect(networkIsDown()).toBe(true);
	expect(fetchMock).toHaveBeenCalledTimes(1);

	for (let i = 0; i < 5; i++) await expect(networkFetch(get())).rejects.toThrow('down');
	expect(fetchMock).toHaveBeenCalledTimes(1);
});

it('notices in the background that the network is back', async () => {
	const fetchMock = silent();
	vi.stubGlobal('fetch', fetchMock);
	const first = expect(networkFetch(get())).rejects.toBeDefined();
	await vi.advanceTimersByTimeAsync(REQUEST_TIMEOUT_MS);
	await first;

	// The probe finds no network: still down, and it tries again later.
	await vi.advanceTimersByTimeAsync(PROBE_EVERY_MS + REQUEST_TIMEOUT_MS);
	expect(networkIsDown()).toBe(true);

	// The server answers, even with a refusal (401 for a signed-out visitor): the network works.
	vi.stubGlobal(
		'fetch',
		vi.fn(async () => new Response('{}', { status: 401 }))
	);
	await vi.advanceTimersByTimeAsync(PROBE_EVERY_MS + REQUEST_TIMEOUT_MS);
	expect(networkIsDown()).toBe(false);
	expect((await networkFetch(get())).status).toBe(401);
});

it('passes answers through and leaves changes alone', async () => {
	const fetchMock = vi.fn(async () => new Response('{}'));
	vi.stubGlobal('fetch', fetchMock);
	expect((await networkFetch(get())).status).toBe(200);
	await networkFetch(new Request('http://x.test/api/x', { method: 'POST', body: '{}' }));
	expect(fetchMock).toHaveBeenCalledTimes(2);
	expect(networkIsDown()).toBe(false);
});

it('fails at once when the browser knows it is offline', async () => {
	const fetchMock = vi.fn(async () => new Response('{}'));
	vi.stubGlobal('fetch', fetchMock);
	vi.stubGlobal('navigator', { onLine: false });
	await expect(networkFetch(get())).rejects.toThrow('down');
	expect(fetchMock).not.toHaveBeenCalled();
});
