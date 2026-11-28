import { describe, expect, it } from "vitest";
import {
	adjust,
	group,
	hasSideboardChange,
	idsFor,
	isValidSideboarding,
	NO_SIDEBOARDING,
	total,
} from "../matches";

const card = (id: string, name: string) => ({ id, nombre: name });

describe("group", () => {
	it("joins the copies by name and keeps the order", () => {
		const g = group([card("a", "Bosque"), card("b", "Isla"), card("c", "Bosque")]);
		expect(g).toEqual([
			{ nombre: "Bosque", ids: ["a", "c"] },
			{ nombre: "Isla", ids: ["b"] },
		]);
	});
	it("without cards, nothing", () => {
		expect(group([])).toEqual([]);
	});
});

describe("adjust", () => {
	it("goes up and down without leaving 0 to max", () => {
		let c = adjust({}, "Bosque", 1, 3);
		c = adjust(c, "Bosque", 1, 3);
		expect(c).toEqual({ Bosque: 2 });
		expect(adjust(c, "Bosque", 5, 3)).toEqual({ Bosque: 3 });
		expect(adjust(c, "Bosque", -9, 3)).toEqual({});
	});
	it("does not touch the others", () => {
		expect(adjust({ Isla: 1 }, "Bosque", 1, 4)).toEqual({ Isla: 1, Bosque: 1 });
	});
});

describe("idsFor", () => {
	const groups = group([card("a", "Bosque"), card("c", "Bosque"), card("b", "Isla")]);
	it("takes the first copies of each group", () => {
		expect(idsFor(groups, { Bosque: 1, Isla: 1 })).toEqual(["a", "b"]);
		expect(idsFor(groups, { Bosque: 2 })).toEqual(["a", "c"]);
	});
	it("does not invent copies that do not exist", () => {
		expect(idsFor(groups, { Isla: 5 })).toEqual(["b"]);
		expect(idsFor(groups, { Otra: 2 })).toEqual([]);
	});
});

describe("isValidSideboarding", () => {
	it("the same number of cards is needed in as out", () => {
		expect(isValidSideboarding(NO_SIDEBOARDING)).toBe(true);
		expect(isValidSideboarding({ sale: { A: 2 }, entra: { B: 1, C: 1 } })).toBe(true);
		expect(isValidSideboarding({ sale: { A: 2 }, entra: { B: 1 } })).toBe(false);
	});
	it("says whether there is something to change", () => {
		expect(hasSideboardChange(NO_SIDEBOARDING)).toBe(false);
		expect(hasSideboardChange({ sale: { A: 1 }, entra: {} })).toBe(true);
		expect(total({ A: 2, B: 3 })).toBe(5);
	});
});
