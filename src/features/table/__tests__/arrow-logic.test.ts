import { describe, expect, it } from "vitest";
import type { Arrow } from "@/bindings/Arrow";
import { arrowheadId, attackersOf, endpointOwner, entryFrom } from "../arrow-logic";

const cards = { 7: { controlador: 1 }, 8: { controlador: 2 } } as never;
const arrow = (a: Arrow["a"], kind: Arrow["tipo"] = "ataque"): Arrow => ({
	de: { tipo: "carta", id: 3 },
	a,
	tipo: kind,
	deJugador: 0,
});

describe("flechas con varios jugadores", () => {
	it("el extremo es del jugador al que se apunta o de quien controla la carta", () => {
		expect(endpointOwner({ tipo: "jugador", id: 2 }, cards)).toBe(2);
		expect(endpointOwner({ tipo: "carta", id: 7 }, cards)).toBe(1);
		expect(endpointOwner({ tipo: "carta", id: 99 }, cards)).toBeNull();
	});
	it("cuenta los ataques contra un jugador y sus cartas, no los objetivos", () => {
		const fs = [
			arrow({ tipo: "jugador", id: 1 }),
			arrow({ tipo: "carta", id: 7 }),
			arrow({ tipo: "carta", id: 7 }, "objetivo"),
			arrow({ tipo: "carta", id: 8 }),
		];
		expect(attackersOf(fs, cards, 1)).toBe(2);
		expect(attackersOf(fs, cards, 2)).toBe(1);
		expect(attackersOf(fs, cards, 0)).toBe(0);
	});
	it("cada color tiene un id de punta válido para SVG", () => {
		expect(arrowheadId("#e11d48")).toBe("punta-e11d48");
		expect(arrowheadId("rgb(1, 2, 3)")).toBe("punta-rgb123");
	});
});

describe("entradaDesde", () => {
	it("sin otra mesa conocida, arriba en el centro", () => {
		expect(entryFrom(1000, 600, undefined)).toEqual({ x: 500, y: 30 });
	});

	it("entra por el borde que da a la otra mesa", () => {
		// La otra mesa, a la derecha: borde derecho, a media altura.
		expect(entryFrom(1000, 600, { x: 1500, y: 300 })).toEqual({ x: 976, y: 300 });
		// Arriba a la izquierda, en diagonal: toca antes el borde de arriba.
		const p = entryFrom(1000, 600, { x: 0, y: -300 });
		expect(p.y).toBeCloseTo(24);
		expect(p.x).toBeGreaterThan(0);
		expect(p.x).toBeLessThan(500);
	});
});
