import { describe, expect, it } from "vitest";
import { LatestLoad } from "@/lib/live-image";

/** A fake loader: it stores the loads and finishes them when told to. */
function manualLoader() {
	const pending: { url: string; ready: (ok: boolean) => void }[] = [];
	return {
		pending: pending,
		load: (url: string, ready: (ok: boolean) => void) => pending.push({ url, ready: ready }),
		finish(ok = true) {
			const p = pending.shift();
			p?.ready(ok);
			return p?.url;
		},
	};
}

describe("LatestLoad", () => {
	it("loads one at a time and, of those requested meanwhile, only the last", () => {
		const c = manualLoader();
		const seenIds: string[] = [];
		const payload = new LatestLoad(c.load, (u) => seenIds.push(u));
		payload.request("a");
		payload.request("b");
		payload.request("c");
		payload.request("d");
		expect(c.pending.map((p) => p.url)).toEqual(["a"]);
		c.finish();
		// «b» and «c» are skipped: after «a» it goes straight to «d».
		expect(c.pending.map((p) => p.url)).toEqual(["d"]);
		c.finish();
		expect(seenIds).toEqual(["a", "d"]);
		expect(payload.busy).toBe(false);
	});

	it("an image that fails is not shown, but it goes on with the next one", () => {
		const c = manualLoader();
		const seenIds: string[] = [];
		const payload = new LatestLoad(c.load, (u) => seenIds.push(u));
		payload.request("mala");
		payload.request("buena");
		c.finish(false);
		c.finish(true);
		expect(seenIds).toEqual(["buena"]);
	});

	it("requesting the one already loading does not repeat it", () => {
		const c = manualLoader();
		const payload = new LatestLoad(c.load, () => {});
		payload.request("a");
		payload.request("b");
		payload.request("a");
		c.finish();
		expect(c.pending).toHaveLength(0);
	});

	it("reports when it is busy", () => {
		const c = manualLoader();
		const states: boolean[] = [];
		const payload = new LatestLoad(
			c.load,
			() => {},
			(o) => states.push(o),
		);
		payload.request("a");
		payload.request("b");
		c.finish();
		c.finish();
		// Busy from «a» to «b» without going idle in between.
		expect(states).toEqual([true, false]);
	});

	it("a loader that finishes immediately (from cache) also works", () => {
		const seenIds: string[] = [];
		const payload = new LatestLoad(
			(_u, ready) => ready(true),
			(u) => seenIds.push(u),
		);
		payload.request("a");
		payload.request("b");
		expect(seenIds).toEqual(["a", "b"]);
		expect(payload.busy).toBe(false);
	});
});
