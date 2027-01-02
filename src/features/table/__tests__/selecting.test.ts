import { describe, expect, it } from "vitest";
import { KINDS, STATES, sameName, selectionWith } from "../selecting";

const on = (id: number, name: string, extra = {}) => ({
	id,
	origin: { name },
	faceDown: false,
	zone: { type: "owned", player: 0, zone: "battlefield" },
	...extra,
});

describe("choosing cards by what they are", () => {
	it("from the whole battlefield, among the chosen ones or added to them", () => {
		expect(selectionWith("all", [1, 2], [2, 3])).toEqual([2, 3]);
		expect(selectionWith("among", [1, 2], [2, 3])).toEqual([2]);
		expect(selectionWith("add", [1, 2], [2, 3])).toEqual([1, 2, 3]);
	});
	it("the ones with the same name, on the same battlefield and that are seen", () => {
		const cards = {
			1: on(1, "Cat"),
			2: on(2, "Cat"),
			3: on(3, "Dog"),
			4: on(4, "Cat", { faceDown: true }),
			5: on(5, "Cat", { zone: { type: "owned", player: 1, zone: "battlefield" } }),
			6: on(6, "Cat", { zone: { type: "owned", player: 0, zone: "graveyard" } }),
		} as never;
		expect(sameName(cards, on(1, "Cat") as never)).toEqual([1, 2]);
		expect(sameName(cards, on(4, "Cat", { faceDown: true }) as never)).toEqual([]);
	});
	it("each row of the menu asks for something different", () => {
		const asked = [...KINDS, ...STATES].map((k) => JSON.stringify(k.filter));
		expect(new Set(asked).size).toBe(asked.length);
	});
});
