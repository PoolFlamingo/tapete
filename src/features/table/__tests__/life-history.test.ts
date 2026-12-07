import { beforeEach, describe, expect, it } from "vitest";
import { emitEffect } from "../effects";
import { isPartial, MAX_ENTRIES, resetLifeHistory, useLifeHistory } from "../life-history";

const life = (player: number, delta: number, total: number, seq: number) =>
	emitEffect({ kind: "life", player, delta, total, seq, actor: 0, turn: 2 });

describe("the life history", () => {
	beforeEach(() => resetLifeHistory(1));
	it("notes each change of the bus with who, turn and total", () => {
		life(1, -3, 37, 5);
		life(1, 2, 39, 6);
		expect(useLifeHistory.getState().byPlayer[1]).toEqual([
			{ seq: 5, turn: 2, actor: 0, delta: -3, total: 37 },
			{ seq: 6, turn: 2, actor: 0, delta: 2, total: 39 },
		]);
	});
	it("the last total is the life shown", () => {
		life(0, -1, 39, 1);
		life(0, -4, 35, 2);
		const list = useLifeHistory.getState().byPlayer[0] ?? [];
		expect(list[list.length - 1]?.total).toBe(35);
	});
	it("starting again (a full view) empties it and says where it starts", () => {
		life(0, -1, 39, 1);
		resetLifeHistory(4);
		expect(useLifeHistory.getState().byPlayer).toEqual({});
		expect(isPartial(useLifeHistory.getState().since)).toBe(true);
		expect(isPartial(1)).toBe(false);
		expect(isPartial(null)).toBe(false);
	});
	it("does not grow without end", () => {
		for (let i = 0; i < MAX_ENTRIES + 20; i++) life(0, -1, 40 - i, i);
		expect(useLifeHistory.getState().byPlayer[0]).toHaveLength(MAX_ENTRIES);
	});
});
