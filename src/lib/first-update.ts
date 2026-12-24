import { FRESH_INSTALL } from "@/lib/storage-keys";
import { version } from "../../package.json";

/**
 * **Whether the app updates itself before opening.** The website always offers the same Windows
 * installer, on purpose: SmartScreen trusts a file by how many people have run that exact file, and an
 * unsigned one starts from zero with every version. So whoever installs gets an old version, and:
 *
 * - `fresh`: opened for the first time. It updates by itself, without asking; if it cannot (no
 *   connection), it opens as it is and the usual update does it later.
 * - `older`: the data was last used by a newer version (somebody uninstalled and installed again with
 *   the fixed installer). 🛑 It must update **before** opening the library: this version does not know
 *   what a newer one wrote and would save the decks without it. Without a connection it asks.
 *
 * Only on Windows: the other systems always download the latest version.
 */
export type FirstUpdate = "none" | "fresh" | "older";

/** The version of this build: the four places that carry it always agree (`scripts/release.mjs`). */
export const APP_VERSION: string = version;

/** The newest version that has opened this data. */
const VERSION_KEY = "tapete.lastVersion";
/** The version the last update before opening was going to install. */
const ATTEMPT_KEY = "tapete.firstUpdateAttempt";

/** Positive if `a` is newer than `b`. What is not a number counts as 0. */
export function compareVersions(a: string, b: string): number {
	const parts = (v: string) => v.split(".").map((x) => Number.parseInt(x, 10) || 0);
	const [x, y] = [parts(a), parts(b)];
	for (let i = 0; i < Math.max(x.length, y.length); i++) {
		const d = (x[i] ?? 0) - (y[i] ?? 0);
		if (d !== 0) return d;
	}
	return 0;
}

export function decideFirstUpdate(p: {
	windows: boolean;
	fresh: boolean;
	current: string;
	last: string | null;
}): FirstUpdate {
	if (!p.windows) return "none";
	if (p.last !== null && compareVersions(p.last, p.current) > 0) return "older";
	return p.fresh && p.last === null ? "fresh" : "none";
}

function read(key: string): string | null {
	try {
		return localStorage.getItem(key);
	} catch {
		return null;
	}
}

function write(key: string, value: string) {
	try {
		localStorage.setItem(key, value);
	} catch {
		// Without storage: the next start decides again.
	}
}

/** What this start has to do. */
export function firstUpdate(): FirstUpdate {
	return decideFirstUpdate({
		windows: navigator.userAgent.includes("Windows"),
		fresh: FRESH_INSTALL,
		current: APP_VERSION,
		last: read(VERSION_KEY),
	});
}

/**
 * Notes that this version opens the data. An older one than the last does not replace it: the next
 * start has to go on noticing that the data is newer.
 */
export function rememberVersion() {
	const last = read(VERSION_KEY);
	if (last === null || compareVersions(APP_VERSION, last) > 0) write(VERSION_KEY, APP_VERSION);
	// The attempt went well: installing the old one again some day has to be able to repeat it.
	const attempt = read(ATTEMPT_KEY);
	if (attempt !== null && compareVersions(APP_VERSION, attempt) >= 0) forgetAttempt();
}

/**
 * Notes that `version` is about to be installed; `false` if it was already tried and here we are
 * again: the installer did not do its job, and trying by itself once more would restart for ever.
 */
export function noteAttempt(version: string): boolean {
	if (read(ATTEMPT_KEY) === version) return false;
	write(ATTEMPT_KEY, version);
	return true;
}

/** The person asks for another go. */
export function forgetAttempt() {
	try {
		localStorage.removeItem(ATTEMPT_KEY);
	} catch {
		// Without storage there is nothing noted.
	}
}
