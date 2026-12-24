import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import { create } from "zustand";
import type { UpdateInfo } from "@/bindings/UpdateInfo";
import { LIMITS, runFirstUpdate } from "../first-update-run";

const info: UpdateInfo = {
	version: "4.9.0",
	current: "4.3.5",
	notes: null,
	date: null,
	needsPermission: false,
};
const never = <T>() => new Promise<T>(() => {});

type Fake = {
	step: string;
	progress: number;
	start: () => Promise<boolean>;
	search: () => Promise<UpdateInfo | null>;
	download: () => Promise<boolean>;
	install: () => Promise<void>;
};

function store(over: Partial<Fake> = {}) {
	const install = vi.fn(async () => {});
	const s = create<Fake>()((set) => ({
		step: "idle",
		progress: 0,
		start: async () => true,
		search: async () => {
			set({ step: "available" });
			return info;
		},
		download: async () => {
			set({ step: "ready" });
			return true;
		},
		install,
		...over,
	}));
	return { s, install };
}

/** What `finished` gives, or `"waiting"` if it has not ended yet. */
async function outcome(p: Promise<boolean>) {
	return Promise.race([p, vi.advanceTimersByTimeAsync(0).then(() => "waiting")]);
}

describe("updating before opening", () => {
	beforeEach(() => void vi.useFakeTimers());
	afterEach(() => void vi.useRealTimers());

	it("looks, downloads and installs by itself", async () => {
		const { s, install } = store();
		const run = runFirstUpdate(s, () => true);
		expect(await outcome(run.finished)).toBe("waiting");
		expect(install).toHaveBeenCalledOnce();
	});

	it("already the latest, or a copy that cannot update: it opens", async () => {
		const { s } = store({ search: async () => null });
		s.setState({ step: "up-to-date" });
		expect(await outcome(runFirstUpdate(s, () => true).finished)).toBe(true);
		const dev = store({ start: async () => false });
		expect(await outcome(runFirstUpdate(dev.s, () => true).finished)).toBe(true);
	});

	it("without a connection it does not say it is up to date", async () => {
		const { s } = store({ search: async () => null });
		expect(await outcome(runFirstUpdate(s, () => true).finished)).toBe(false);
	});

	it("GitHub does not answer: it stops waiting", async () => {
		const { s, install } = store({ search: never });
		const run = runFirstUpdate(s, () => true);
		await vi.advanceTimersByTimeAsync(LIMITS.checkMs);
		expect(await outcome(run.finished)).toBe(false);
		expect(install).not.toHaveBeenCalled();
	});

	it("a slow download that advances is not cut; a stuck one is", async () => {
		const { s } = store({ download: never });
		const run = runFirstUpdate(s, () => true);
		await vi.advanceTimersByTimeAsync(0);
		s.setState({ step: "downloading" });
		for (let i = 1; i <= 5; i++) {
			await vi.advanceTimersByTimeAsync(LIMITS.downloadMs - 1);
			s.setState({ progress: i });
		}
		expect(await outcome(run.finished)).toBe("waiting");
		await vi.advanceTimersByTimeAsync(LIMITS.downloadMs);
		expect(await outcome(run.finished)).toBe(false);
	});

	it("once the person opens the app, it is not installed under their feet", async () => {
		let arrive: (ok: boolean) => void = () => {};
		const { s, install } = store({
			download: () =>
				new Promise<boolean>((r) => {
					arrive = r;
				}),
		});
		const run = runFirstUpdate(s, () => true);
		await vi.advanceTimersByTimeAsync(0);
		run.release();
		arrive(true);
		expect(await outcome(run.finished)).toBe(false);
		expect(install).not.toHaveBeenCalled();
	});

	it("an attempt already made is not repeated: no restarting for ever", async () => {
		const { s, install } = store();
		expect(await outcome(runFirstUpdate(s, () => false).finished)).toBe(false);
		expect(install).not.toHaveBeenCalled();
	});

	it("the installer fails, or never closes the app", async () => {
		const bad = store({
			install: async () => {
				throw new Error("no");
			},
		});
		expect(await outcome(runFirstUpdate(bad.s, () => true).finished)).toBe(false);
		const { s } = store({ install: async () => {} });
		const run = runFirstUpdate(s, () => true);
		await vi.advanceTimersByTimeAsync(0);
		s.setState({ step: "installing" });
		await vi.advanceTimersByTimeAsync(LIMITS.installMs);
		expect(await outcome(run.finished)).toBe(false);
	});
});
