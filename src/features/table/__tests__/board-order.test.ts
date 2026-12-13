import { describe, expect, it } from "vitest";
import { moveBoard, tableKey, withCustomOrder } from "../board-order";

describe("the order of the boards, chosen by hand", () => {
	it("without a chosen order, the factory one", () => {
		expect(withCustomOrder([0, 1, 2], undefined)).toEqual([0, 1, 2]);
	});
	it("the chosen one first; whoever it does not name, at the end", () => {
		expect(withCustomOrder([0, 1, 2, 3], [2, 0])).toEqual([2, 0, 1, 3]);
		// Someone who left is not painted.
		expect(withCustomOrder([0, 1], [5, 1, 0])).toEqual([1, 0]);
	});
	it("a board moves one place without leaving the list", () => {
		expect(moveBoard([0, 1, 2], 2, -1)).toEqual([0, 2, 1]);
		expect(moveBoard([0, 1, 2], 0, -1)).toEqual([0, 1, 2]);
		expect(moveBoard([0, 1, 2], 2, 1)).toEqual([0, 1, 2]);
	});
	it("each table, its own", () => {
		expect(tableKey([0, 1, 2])).not.toBe(tableKey([0, 1]));
	});
});
