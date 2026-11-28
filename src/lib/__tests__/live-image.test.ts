import { describe, expect, it } from "vitest";
import { LatestLoad } from "@/lib/live-image";

/** Un cargador de mentira: guarda las cargas y las termina cuando se le dice. */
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

describe("CargaUltima", () => {
	it("carga de una en una y, de las pedidas mientras tanto, solo la última", () => {
		const c = manualLoader();
		const seenIds: string[] = [];
		const payload = new LatestLoad(c.cargar, (u) => seenIds.push(u));
		payload.pedir("a");
		payload.pedir("b");
		payload.pedir("c");
		payload.pedir("d");
		expect(c.pendientes.map((p) => p.url)).toEqual(["a"]);
		c.acabar();
		// «b» y «c» se saltan: tras «a» va directamente «d».
		expect(c.pendientes.map((p) => p.url)).toEqual(["d"]);
		c.acabar();
		expect(seenIds).toEqual(["a", "d"]);
		expect(payload.ocupado).toBe(false);
	});

	it("una imagen que falla no se muestra, pero se sigue con la siguiente", () => {
		const c = manualLoader();
		const seenIds: string[] = [];
		const payload = new LatestLoad(c.cargar, (u) => seenIds.push(u));
		payload.pedir("mala");
		payload.pedir("buena");
		c.acabar(false);
		c.acabar(true);
		expect(seenIds).toEqual(["buena"]);
	});

	it("pedir la misma que está cargando no la repite", () => {
		const c = manualLoader();
		const payload = new LatestLoad(c.cargar, () => {});
		payload.pedir("a");
		payload.pedir("b");
		payload.pedir("a");
		c.acabar();
		expect(c.pendientes).toHaveLength(0);
	});

	it("avisa de cuándo está ocupada", () => {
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
		// Ocupada de «a» a «b» sin pasar por libre entre medias.
		expect(states).toEqual([true, false]);
	});

	it("un cargador que termina enseguida (de caché) también funciona", () => {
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
