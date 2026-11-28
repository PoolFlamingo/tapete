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
	jugador: 0,
	activo: 1,
	ultimoDano: undefined,
	vivos: [0, 1, 2],
} as const;

describe("defaultEliminator", () => {
	it("by commander, the commander's owner", () => {
		expect(defaultEliminator({ ...base, causa: { tipo: "comandante", de: 2, carta: 9 } })).toBe(2);
	});
	it("before the turn player, whoever was said to have dealt the damage", () => {
		expect(defaultEliminator({ ...base, causa: { tipo: "vida" }, ultimoDano: 2 })).toBe(2);
	});
	it("otherwise, the turn player", () => {
		expect(defaultEliminator({ ...base, causa: { tipo: "veneno" } })).toBe(1);
	});
	it("on your own turn or with the active player out, nobody in particular", () => {
		expect(defaultEliminator({ ...base, activo: 0, causa: { tipo: "vida" } })).toBeNull();
		expect(defaultEliminator({ ...base, vivos: [0, 2], causa: { tipo: "vida" } })).toBeNull();
	});
	it("you are not credited yourself even if the commander says so", () => {
		expect(defaultEliminator({ ...base, causa: { tipo: "comandante", de: 0, carta: 3 } })).toBe(1);
	});
});

describe("shouldAskDamage", () => {
	const ok = {
		total: MIN_DAMAGE,
		jugador: 0,
		activo: 1,
		vivos: [0, 1, 2],
		controlado: true,
		terminada: false,
	};
	it("asks with 5 or more on someone else's turn", () => {
		expect(shouldAskDamage(ok)).toBe(true);
		expect(shouldAskDamage({ ...ok, total: MIN_DAMAGE - 1 })).toBe(false);
	});
	it("not on your own turn, nor if the active player is out, nor once the game is over", () => {
		expect(shouldAskDamage({ ...ok, activo: 0 })).toBe(false);
		expect(shouldAskDamage({ ...ok, vivos: [0, 2] })).toBe(false);
		expect(shouldAskDamage({ ...ok, terminada: true })).toBe(false);
	});
	it("only whoever can be answered for, and if still alive", () => {
		expect(shouldAskDamage({ ...ok, controlado: false })).toBe(false);
		expect(shouldAskDamage({ ...ok, vivos: [1, 2] })).toBe(false);
	});
});

describe("small sums", () => {
	it("life lost is not negative", () => {
		expect(lifeLost(40, 33)).toBe(7);
		expect(lifeLost(33, 40)).toBe(0);
	});
	it("switching commander changes the key", () => {
		expect(causeKey({ tipo: "comandante", de: 1, carta: 4 })).not.toBe(
			causeKey({ tipo: "comandante", de: 1, carta: 5 }),
		);
		expect(causeKey({ tipo: "vida" })).toBe("vida");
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
