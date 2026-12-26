import { describe, expect, it } from "vitest";
import type { Arrow } from "@/bindings/Arrow";
import {
	arrowheadId,
	attackersOf,
	attackersOfGhost,
	endpointOwner,
	entryFrom,
} from "../arrow-logic";

const cards = { 7: { controller: 1 }, 8: { controller: 2 } } as never;
const arrow = (a: Arrow["to"], kind: Arrow["kind"] = "attack"): Arrow => ({
	from: { type: "card", id: 3 },
	to: a,
	kind: kind,
	ofPlayer: 0,
});

describe("arrows with several players", () => {
	it("the end belongs to the targeted player or to whoever controls the card", () => {
		expect(endpointOwner({ type: "player", id: 2 }, cards)).toBe(2);
		expect(endpointOwner({ type: "card", id: 7 }, cards)).toBe(1);
		expect(endpointOwner({ type: "card", id: 99 }, cards)).toBeNull();
	});
	it("counts attacks against a player and their cards, not targets", () => {
		const fs = [
			arrow({ type: "player", id: 1 }),
			arrow({ type: "card", id: 7 }),
			arrow({ type: "card", id: 7 }, "target"),
			arrow({ type: "card", id: 8 }),
		];
		expect(attackersOf(fs, cards, 1)).toBe(2);
		expect(attackersOf(fs, cards, 2)).toBe(1);
		expect(attackersOf(fs, cards, 0)).toBe(0);
	});
	it("a pile of tokens counts for all of them, against a player or a ghost", () => {
		const piled = { ...(cards as object), 4: { controller: 0, amount: 5 } } as never;
		const pile = (to: Arrow["to"]): Arrow => ({ ...arrow(to), from: { type: "card", id: 4 } });
		const fs = [
			arrow({ type: "ghost" }),
			pile({ type: "ghost" }),
			arrow({ type: "otherGhost", id: 0 }),
			pile({ type: "otherGhost", id: 1 }),
			pile({ type: "player", id: 1 }),
			arrow({ type: "card", id: 7 }),
		];
		expect(attackersOfGhost(fs, piled, null)).toBe(6);
		expect(attackersOfGhost(fs, piled, 0)).toBe(1);
		expect(attackersOfGhost(fs, piled, 1)).toBe(5);
		expect(attackersOf(fs, piled, 1)).toBe(6);
	});
	it("each color has an arrowhead id that is valid for SVG", () => {
		expect(arrowheadId("#e11d48")).toBe("arrowhead-e11d48");
		expect(arrowheadId("rgb(1, 2, 3)")).toBe("arrowhead-rgb123");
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
