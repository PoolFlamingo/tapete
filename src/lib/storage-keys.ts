/**
 * **The `localStorage` keys moved from `proxybuilder.*` to `tapete.*`** in 4.3. Importing this module
 * moves what an earlier version left, once: a store that reads while it loads imports it first
 * (`import "@/lib/storage-keys"`), because the order of the rest of the modules is not guaranteed.
 */
const EARLIER = "proxybuilder.";
const CURRENT = "tapete.";

/** Moves the earlier keys; one already under its current name wins. */
export function moveStorageKeys(storage: Storage) {
	const keys = Array.from({ length: storage.length }, (_, i) => storage.key(i));
	for (const key of keys) {
		// Also `react-resizable-panels:proxybuilder.…`, the panel sizes.
		if (!key || !/(^|:)proxybuilder\./.test(key)) continue;
		const value = storage.getItem(key);
		const current = key.replace(EARLIER, CURRENT);
		if (value !== null && storage.getItem(current) === null) storage.setItem(current, value);
		storage.removeItem(key);
	}
}

/** Is there nothing of ours stored? The app has never been opened here (or its data was deleted). */
export function isFreshStorage(storage: Storage): boolean {
	for (let i = 0; i < storage.length; i++) {
		if (/(^|:)tapete\./.test(storage.key(i) ?? "")) return false;
	}
	return true;
}

let fresh = false;
try {
	moveStorageKeys(localStorage);
	fresh = isFreshStorage(localStorage);
} catch {
	// Without storage (or full): the earlier ones stay and it is tried again next time.
}

/**
 * The app had never been opened here when it started. It is looked at in this module because it is the
 * first one: the theme and the preferences are written moments later.
 */
export const FRESH_INSTALL = fresh;
