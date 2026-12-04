// SPDX-License-Identifier: AGPL-3.0-or-later
// `Promise.withResolvers` is used all over pdf.js, and even its legacy build does not bring it (it polyfills
// `Map.prototype.getOrInsertComputed` and others, but not this). Browsers before Chrome 119, Safari 17.4 and Firefox 121
// throw "Promise.withResolvers is not a function" as soon as a PDF is opened. Imported before pdf.js, on the page and in
// the worker.
if (typeof Promise.withResolvers !== 'function') {
	Object.defineProperty(Promise, 'withResolvers', {
		configurable: true,
		writable: true,
		value: function withResolvers<T>() {
			let resolve!: (value: T | PromiseLike<T>) => void;
			let reject!: (reason?: unknown) => void;
			const promise = new (this as PromiseConstructor)<T>((res, rej) => {
				resolve = res;
				reject = rej;
			});
			return { promise, resolve, reject };
		}
	});
}

export {};
