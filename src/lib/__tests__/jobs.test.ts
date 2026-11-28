import { beforeEach, describe, expect, it, vi } from "vitest";

/** Fake event listeners: `emit` dispatches to those still listening. */
const listeners = new Map<string, Set<(c: unknown) => void>>();
const removed: string[] = [];
vi.mock("@/lib/ipc", () => ({
	on: vi.fn(async (eventName: string, f: (c: unknown) => void) => {
		const set = listeners.get(eventName) ?? new Set();
		set.add(f);
		listeners.set(eventName, set);
		return () => {
			set.delete(f);
			removed.push(eventName);
		};
	}),
}));

import { runJob } from "@/lib/jobs";

function emit(eventName: string, payload: unknown) {
	for (const f of [...(listeners.get(eventName) ?? [])]) f(payload);
}

const listenerCount = (eventName: string) => listeners.get(eventName)?.size ?? 0;

describe("runJob", () => {
	beforeEach(() => {
		listeners.clear();
		removed.length = 0;
	});

	it("listens before launching and dispatches its job's progress", async () => {
		const progressUpdates: unknown[] = [];
		const t = await runJob(
			"export://progress",
			"export://done",
			async () => {
				expect(listenerCount("export://progress")).toBe(1);
				expect(listenerCount("export://done")).toBe(1);
				return 7;
			},
			(p) => progressUpdates.push(p),
		);
		expect(t.jobId).toBe(7);
		emit("export://progress", { jobId: 7, done: 1 });
		emit("export://progress", { jobId: 8, done: 99 });
		expect(progressUpdates).toEqual([{ jobId: 7, done: 1 }]);
		emit("export://done", { jobId: 8, error: null });
		emit("export://done", { jobId: 7, error: null, pages: 3 });
		await expect(t.fin).resolves.toEqual({ jobId: 7, error: null, pages: 3 });
		// On finishing it stops listening to both events.
		expect(listenerCount("export://progress")).toBe(0);
		expect(listenerCount("export://done")).toBe(0);
	});

	it("what arrives before the id is known is stored and dispatched later", async () => {
		const progressUpdates: unknown[] = [];
		const t = await runJob(
			"resolve://progress",
			"resolve://done",
			async () => {
				// A job so short that it ends before the invoke returns.
				emit("resolve://progress", { jobId: 3, done: 1 });
				emit("resolve://progress", { jobId: 4, done: 1 });
				emit("resolve://progress", { jobId: 3, done: 2 });
				emit("resolve://done", { jobId: 4, error: null });
				emit("resolve://done", { jobId: 3, error: null });
				return 3;
			},
			(p) => progressUpdates.push(p),
		);
		expect(progressUpdates).toEqual([
			{ jobId: 3, done: 1 },
			{ jobId: 3, done: 2 },
		]);
		await expect(t.fin).resolves.toEqual({ jobId: 3, error: null });
		expect(listenerCount("resolve://done")).toBe(0);
	});

	it("if launching fails, it stops listening and propagates the error", async () => {
		await expect(
			runJob(
				"design://progress",
				"design://done",
				async () => {
					throw { code: "Db", params: {} };
				},
				() => {},
			),
		).rejects.toEqual({ code: "Db", params: {} });
		expect(listenerCount("design://progress")).toBe(0);
		expect(listenerCount("design://done")).toBe(0);
		expect(removed.sort()).toEqual(["design://done", "design://progress"]);
	});

	it("ending with an error also resolves the promise (does not reject it)", async () => {
		const t = await runJob(
			"designpng://progress",
			"designpng://done",
			async () => 1,
			() => {},
		);
		const final = { jobId: 1, files: 0, error: { code: "Cancelled", params: {} } };
		emit("designpng://done", final);
		await expect(t.fin).resolves.toEqual(final);
	});

	it("after the end no more progress is dispatched", async () => {
		const progressUpdates: unknown[] = [];
		const t = await runJob(
			"identify://progress",
			"identify://done",
			async () => 2,
			(p) => progressUpdates.push(p),
		);
		emit("identify://done", { jobId: 2 });
		await t.fin;
		emit("identify://progress", { jobId: 2, done: 5 });
		expect(progressUpdates).toEqual([]);
	});
});
