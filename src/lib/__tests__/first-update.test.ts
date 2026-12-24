import { beforeEach, describe, expect, it, vi } from "vitest";

const data = new Map<string, string>();
vi.stubGlobal("localStorage", {
	get length() {
		return data.size;
	},
	key: (i: number) => [...data.keys()][i] ?? null,
	getItem: (k: string) => data.get(k) ?? null,
	setItem: (k: string, v: string) => void data.set(k, v),
	removeItem: (k: string) => void data.delete(k),
	clear: () => data.clear(),
});

const { APP_VERSION, compareVersions, decideFirstUpdate, noteAttempt, rememberVersion } =
	await import("../first-update");
const { isFreshStorage } = await import("../storage-keys");

const base = { windows: true, fresh: false, current: "4.3.5", last: null };

describe("the update before opening", () => {
	beforeEach(() => data.clear());

	it("compares versions by number, not by text", () => {
		expect(compareVersions("4.10.0", "4.9.9")).toBeGreaterThan(0);
		expect(compareVersions("4.3.5", "4.3.5")).toBe(0);
		expect(compareVersions("4.3", "4.3.1")).toBeLessThan(0);
	});

	it("only on Windows and the first time it is opened", () => {
		expect(decideFirstUpdate({ ...base, fresh: true })).toBe("fresh");
		expect(decideFirstUpdate({ ...base, fresh: true, windows: false })).toBe("none");
		expect(decideFirstUpdate({ ...base, fresh: true, last: "4.3.5" })).toBe("none");
	});

	it("whoever already had the app notices nothing", () => {
		expect(decideFirstUpdate(base)).toBe("none");
		expect(decideFirstUpdate({ ...base, last: "4.3.4" })).toBe("none");
		expect(decideFirstUpdate({ ...base, last: "4.3.5" })).toBe("none");
	});

	it("data from a newer version is not opened without updating", () => {
		expect(decideFirstUpdate({ ...base, last: "4.10.0" })).toBe("older");
	});

	it("an older version does not hide that the data is newer", () => {
		data.set("tapete.lastVersion", "99.0.0");
		rememberVersion();
		expect(data.get("tapete.lastVersion")).toBe("99.0.0");
		data.set("tapete.lastVersion", "1.0.0");
		rememberVersion();
		expect(data.get("tapete.lastVersion")).toBe(APP_VERSION);
	});

	it("does not try the same version twice by itself, until it gets installed", () => {
		expect(noteAttempt("99.0.0")).toBe(true);
		expect(noteAttempt("99.0.0")).toBe(false);
		rememberVersion();
		expect(noteAttempt("99.0.0")).toBe(false);
		data.set("tapete.firstUpdateAttempt", APP_VERSION);
		rememberVersion();
		expect(noteAttempt(APP_VERSION)).toBe(true);
	});

	it("a fresh install has nothing of ours stored", () => {
		expect(isFreshStorage(localStorage)).toBe(true);
		data.set("other", "x");
		expect(isFreshStorage(localStorage)).toBe(true);
		data.set("react-resizable-panels:tapete.paneles", "[1]");
		expect(isFreshStorage(localStorage)).toBe(false);
	});
});
