// SPDX-License-Identifier: AGPL-3.0-or-later
// Takes the place of the service worker of notenwart 0.1.0 and removes it with everything it and its app kept.
self.addEventListener('install', () => self.skipWaiting());
self.addEventListener('activate', (event) => {
	event.waitUntil(
		(async () => {
			for (const key of await caches.keys()) if (key.startsWith('shell-')) await caches.delete(key);
			// Goes through once no page of 0.1.0 has it open any more; nobody waits for that.
			indexedDB.deleteDatabase('notenwart');
			await self.registration.unregister();
			// They show the old app until they are loaded again.
			for (const client of await self.clients.matchAll({ type: 'window' })) await client.navigate('/notenwart/');
		})()
	);
});
