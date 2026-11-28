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

describe("arrows with several players", () => {
	it("the end belongs to the targeted player or to whoever controls the card", () => {
		expect(endpointOwner({ tipo: "jugador", id: 2 }, cards)).toBe(2);
		expect(endpointOwner({ tipo: "carta", id: 7 }, cards)).toBe(1);
		expect(endpointOwner({ tipo: "carta", id: 99 }, cards)).toBeNull();
	});
	it("counts attacks against a player and their cards, not targets", () => {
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
	it("each color has an arrowhead id that is valid for SVG", () => {
		expect(arrowheadId("#e11d48")).toBe("punta-e11d48");
		expect(arrowheadId("rgb(1, 2, 3)")).toBe("punta-rgb123");
	});
});

describe("entryFrom", () => {
	it("with no other known table, top center", () => {
		expect(entryFrom(1000, 600, undefined)).toEqual({ x: 500, y: 30 });
	});

	it("enters from the edge that faces the other table", () => {
		// The other table, to the right: right edge, halfway down.
		expect(entryFrom(1000, 600, { x: 1500, y: 300 })).toEqual({ x: 976, y: 300 });
		// Top left, diagonally: it reaches the top edge first.
		const p = entryFrom(1000, 600, { x: 0, y: -300 });
		expect(p.y).toBeCloseTo(24);
		expect(p.x).toBeGreaterThan(0);
		expect(p.x).toBeLessThan(500);
	});
});
