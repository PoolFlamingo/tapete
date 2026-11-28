import { describe, expect, it } from "vitest";
import { fan, layoutBoard, MAX_POS, posToPx, pxToPos } from "../board-layout";
import { dropDestination } from "../drag";

describe("geometría de la mesa", () => {
	it("de píxeles a posición del motor y vuelta, en tableros de distinto tamaño", () => {
		for (const [w, h] of [
			[1280, 720],
			[1920, 1080],
			[800, 600],
		]) {
			const d = layoutBoard(w, h);
			for (const p of [
				{ x: 0, y: 0 },
				{ x: 5000, y: 2500 },
				{ x: MAX_POS, y: MAX_POS },
			]) {
				const px = posToPx(d.campo, p);
				const rejoin = pxToPos(d.campo, px.x, px.y);
				expect(Math.abs(rejoin.x - p.x)).toBeLessThanOrEqual(1);
				expect(Math.abs(rejoin.y - p.y)).toBeLessThanOrEqual(1);
			}
			// Fuera del campo, se recorta.
			expect(pxToPos(d.campo, -50, -50)).toEqual({ x: 0, y: 0 });
		}
	});

	it("las zonas no se pisan y caben en el tablero", () => {
		const d = layoutBoard(1280, 720, 100, true);
		const rs = Object.values(d.zonas);
		for (const r of rs) {
			expect(r.x + r.w).toBeLessThanOrEqual(1280);
			expect(r.y + r.h).toBeLessThanOrEqual(720);
			expect(r.x).toBeGreaterThanOrEqual(d.mano.x + d.mano.w);
		}
		for (let i = 1; i < rs.length; i++) expect(rs[i].x).toBeGreaterThan(rs[i - 1].x + rs[i - 1].w);
	});

	it("el destino depende de dónde se suelta", () => {
		const d = layoutBoard(1280, 720);
		const library = d.zonas.biblioteca;
		expect(dropDestination(d, library.x + 5, library.y + 5)?.sitio).toEqual({ tipo: "arriba" });
		// Soltar en la mitad de abajo no esconde la carta: sigue yendo arriba.
		expect(dropDestination(d, library.x + 5, library.y + library.h - 5)?.sitio).toEqual({
			tipo: "arriba",
		});
		// Al fondo solo con Mayús.
		expect(dropDestination(d, library.x + 5, library.y + 5, true)?.sitio).toEqual({
			tipo: "abajo",
		});
		const graveyard = d.zonas.cementerio;
		expect(dropDestination(d, graveyard.x + 2, graveyard.y + 2)?.zona).toEqual({
			tipo: "de",
			zona: "cementerio",
		});
		expect(dropDestination(d, d.mano.x + 10, d.mano.y + 10)?.zona).toEqual({
			tipo: "de",
			zona: "mano",
		});
		const onBattlefield = dropDestination(d, 640, 200);
		expect(onBattlefield?.zona).toEqual({ tipo: "de", zona: "campo" });
		expect(onBattlefield?.sitio.tipo).toBe("enCampo");
		expect(dropDestination(d, 5000, 5000)).toBeNull();
	});

	it("el abanico de la mano cabe y no se sale", () => {
		const d = layoutBoard(1280, 720);
		for (const n of [1, 7, 15, 30]) {
			const a = fan(d.mano, n, d.cartaPequena);
			expect(a).toHaveLength(n);
			for (const c of a) {
				expect(c.x - d.cartaPequena.w / 2).toBeGreaterThanOrEqual(d.mano.x - 1);
				expect(c.x + d.cartaPequena.w / 2).toBeLessThanOrEqual(d.mano.x + d.mano.w + 1);
			}
		}
	});
});
