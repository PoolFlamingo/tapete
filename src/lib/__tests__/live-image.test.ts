import { describe, expect, it } from "vitest";
import { LatestLoad } from "@/lib/live-image";

/** A fake loader: it stores the loads and finishes them when told to. */
function manualLoader() {
	const pending: { url: string; listo: (ok: boolean) => void }[] = [];
	return {
		pendientes: pending,
		cargar: (url: string, ready: (ok: boolean) => void) => pending.push({ url, listo: ready }),
		acabar(ok = true) {
			const p = pending.shift();
			p?.listo(ok);
			return p?.url;
		},
	};
}

describe("LatestLoad", () => {
	it("loads one at a time and, of those requested meanwhile, only the last", () => {
		const c = manualLoader();
		const seenIds: string[] = [];
		const payload = new LatestLoad(c.cargar, (u) => seenIds.push(u));
		payload.pedir("a");
		payload.pedir("b");
		payload.pedir("c");
		payload.pedir("d");
		expect(c.pendientes.map((p) => p.url)).toEqual(["a"]);
		c.acabar();
		// «b» and «c» are skipped: after «a» it goes straight to «d».
		expect(c.pendientes.map((p) => p.url)).toEqual(["d"]);
		c.acabar();
		expect(seenIds).toEqual(["a", "d"]);
		expect(payload.ocupado).toBe(false);
	});

	it("an image that fails is not shown, but it goes on with the next one", () => {
		const c = manualLoader();
		const seenIds: string[] = [];
		const payload = new LatestLoad(c.cargar, (u) => seenIds.push(u));
		payload.pedir("mala");
		payload.pedir("buena");
		c.acabar(false);
		c.acabar(true);
		expect(seenIds).toEqual(["buena"]);
	});

	it("requesting the one already loading does not repeat it", () => {
		const c = manualLoader();
		const payload = new LatestLoad(c.cargar, () => {});
		payload.pedir("a");
		payload.pedir("b");
		payload.pedir("a");
		c.acabar();
		expect(c.pendientes).toHaveLength(0);
	});

	it("reports when it is busy", () => {
		const c = manualLoader();
		const states: boolean[] = [];
		const payload = new LatestLoad(
			c.cargar,
			() => {},
			(o) => states.push(o),
		);
		payload.pedir("a");
		payload.pedir("b");
		c.acabar();
		c.acabar();
		// Busy from «a» to «b» without going idle in between.
		expect(states).toEqual([true, false]);
	});

	it("a loader that finishes immediately (from cache) also works", () => {
		const seenIds: string[] = [];
		const payload = new LatestLoad(
			(_u, ready) => ready(true),
			(u) => seenIds.push(u),
		);
		payload.pedir("a");
		payload.pedir("b");
		expect(seenIds).toEqual(["a", "b"]);
		expect(payload.ocupado).toBe(false);
	});
});
