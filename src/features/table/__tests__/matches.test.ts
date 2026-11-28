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

const card = (id: string, name: string) => ({ id, name: name });

describe("group", () => {
	it("joins the copies by name and keeps the order", () => {
		const g = group([card("to", "Bosque"), card("b", "Isla"), card("c", "Bosque")]);
		expect(g).toEqual([
			{ name: "Bosque", ids: ["to", "c"] },
			{ name: "Isla", ids: ["b"] },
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
	const groups = group([card("to", "Bosque"), card("c", "Bosque"), card("b", "Isla")]);
	it("takes the first copies of each group", () => {
		expect(idsFor(groups, { Bosque: 1, Isla: 1 })).toEqual(["to", "b"]);
		expect(idsFor(groups, { Bosque: 2 })).toEqual(["to", "c"]);
	});
	it("does not invent copies that do not exist", () => {
		expect(idsFor(groups, { Isla: 5 })).toEqual(["b"]);
		expect(idsFor(groups, { Otra: 2 })).toEqual([]);
	});
});

describe("isValidSideboarding", () => {
	it("the same number of cards is needed in as out", () => {
		expect(isValidSideboarding(NO_SIDEBOARDING)).toBe(true);
		expect(isValidSideboarding({ leaves: { A: 2 }, enters: { B: 1, C: 1 } })).toBe(true);
		expect(isValidSideboarding({ leaves: { A: 2 }, enters: { B: 1 } })).toBe(false);
	});
	it("says whether there is something to change", () => {
		expect(hasSideboardChange(NO_SIDEBOARDING)).toBe(false);
		expect(hasSideboardChange({ leaves: { A: 1 }, enters: {} })).toBe(true);
		expect(total({ A: 2, B: 3 })).toBe(5);
	});
});
