import { describe, expect, it } from "vitest";
import {
	causeKey,
	defaultEliminator,
	lifeLost,
	MIN_DAMAGE,
	nextAlive,
	secondsAbsent,
	shouldAskDamage,
} from "../death-logic";

const base = {
	player: 0,
	isActive: 1,
	lastDamage: undefined,
	alive: [0, 1, 2],
} as const;

describe("defaultEliminator", () => {
	it("by commander, the commander's owner", () => {
		expect(defaultEliminator({ ...base, cause: { type: "commander", from: 2, card: 9 } })).toBe(2);
	});
	it("before the turn player, whoever was said to have dealt the damage", () => {
		expect(defaultEliminator({ ...base, cause: { type: "life" }, lastDamage: 2 })).toBe(2);
	});
	it("otherwise, the turn player", () => {
		expect(defaultEliminator({ ...base, cause: { type: "poison" } })).toBe(1);
	});
	it("on your own turn or with the active player out, nobody in particular", () => {
		expect(defaultEliminator({ ...base, isActive: 0, cause: { type: "life" } })).toBeNull();
		expect(defaultEliminator({ ...base, alive: [0, 2], cause: { type: "life" } })).toBeNull();
	});
	it("you are not credited yourself even if the commander says so", () => {
		expect(defaultEliminator({ ...base, cause: { type: "commander", from: 0, card: 3 } })).toBe(1);
	});
});

describe("shouldAskDamage", () => {
	const ok = {
		total: MIN_DAMAGE,
		player: 0,
		isActive: 1,
		alive: [0, 1, 2],
		controlled: true,
		finished: false,
	};
	it("asks with 5 or more on someone else's turn", () => {
		expect(shouldAskDamage(ok)).toBe(true);
		expect(shouldAskDamage({ ...ok, total: MIN_DAMAGE - 1 })).toBe(false);
	});
	it("not on your own turn, nor if the active player is out, nor once the game is over", () => {
		expect(shouldAskDamage({ ...ok, isActive: 0 })).toBe(false);
		expect(shouldAskDamage({ ...ok, alive: [0, 2] })).toBe(false);
		expect(shouldAskDamage({ ...ok, finished: true })).toBe(false);
	});
	it("only whoever can be answered for, and if still alive", () => {
		expect(shouldAskDamage({ ...ok, controlled: false })).toBe(false);
		expect(shouldAskDamage({ ...ok, alive: [1, 2] })).toBe(false);
	});
});

describe("small sums", () => {
	it("life lost is not negative", () => {
		expect(lifeLost(40, 33)).toBe(7);
		expect(lifeLost(33, 40)).toBe(0);
	});
	it("switching commander changes the key", () => {
		expect(causeKey({ type: "commander", from: 1, card: 4 })).not.toBe(
			causeKey({ type: "commander", from: 1, card: 5 }),
		);
		expect(causeKey({ type: "life" })).toBe("life");
	});
});

describe("skipping an absent player's turn", () => {
	it("the next one is the next seat still standing", () => {
		expect(nextAlive([0, 1, 2, 3], [0, 1, 2, 3], 1)).toBe(2);
		expect(nextAlive([0, 1, 2, 3], [0, 1, 3], 1)).toBe(3);
		expect(nextAlive([0, 1, 2, 3], [0, 1, 3], 3)).toBe(0);
	});
	it("alone, or with nobody else, there is no next one", () => {
		expect(nextAlive([0, 1], [1], 1)).toBeNull();
		expect(nextAlive([0, 1], [0, 1], 7)).toBeNull();
	});
	it("the seconds count what had already elapsed and what passed since it was known", () => {
		expect(secondsAbsent(12_400, 1_000, 6_000)).toBe(17);
		expect(secondsAbsent(0, 5_000, 4_000)).toBe(0);
	});
});
