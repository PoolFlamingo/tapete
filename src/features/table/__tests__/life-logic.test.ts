import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import {
	actionFor,
	countedTargets,
	createAccumulator,
	createHoldRepeater,
	keyFor,
	type LifeTarget,
	lifeOf,
	sameTarget,
	toggleTarget,
} from "../mobile/life-logic";

const J = (id: number): LifeTarget => ({ kind: "jugador", id });
const F: LifeTarget = { kind: "fantasma" };

describe("the action for each count", () => {
	it("is the same one the board counters send today", () => {
		expect(actionFor(J(2), { what: "vida" }, -3)).toEqual({ type: "life", player: 2, delta: -3 });
		expect(actionFor(F, { what: "vida" }, 5)).toEqual({ type: "ghostLife", delta: 5 });
		const other: LifeTarget = { kind: "otroFantasma", i: 2 };
		expect(actionFor(other, { what: "vida" }, -2)).toEqual({
			type: "otherGhostLife",
			ghost: 2,
			delta: -2,
		});
		expect(actionFor(other, { what: "veneno" }, 1)).toEqual({
			type: "otherGhostPoison",
			ghost: 2,
			delta: 1,
		});
		expect(actionFor(other, { what: "comandante", commander: 7 }, 3)).toEqual({
			type: "otherGhostCommanderDamage",
			ghost: 2,
			commander: 7,
			delta: 3,
		});
		expect(sameTarget(other, { kind: "otroFantasma", i: 2 })).toBe(true);
		expect(sameTarget(other, { kind: "otroFantasma", i: 0 })).toBe(false);
		expect(sameTarget(other, F)).toBe(false);
		expect(actionFor(J(1), { what: "veneno" }, 1)).toEqual({ type: "poison", player: 1, delta: 1 });
		expect(actionFor(F, { what: "veneno" }, -1)).toEqual({ type: "ghostPoison", delta: -1 });
		expect(actionFor(J(0), { what: "comandante", commander: 7 }, 2, 4)).toEqual({
			type: "commanderDamage",
			player: 0,
			commander: 7,
			delta: 2,
		});
		expect(actionFor(F, { what: "comandante", commander: 7 }, 2)).toEqual({
			type: "ghostCommanderDamage",
			commander: 7,
			delta: 2,
		});
	});

	it("commander damage never goes below 0 and with no change sends nothing", () => {
		const c = { what: "comandante", commander: 7 } as const;
		expect(actionFor(J(0), c, -10, 3)).toEqual({
			type: "commanderDamage",
			player: 0,
			commander: 7,
			delta: -3,
		});
		expect(actionFor(J(0), c, -1, 0)).toBeNull();
		expect(actionFor(J(0), { what: "vida" }, 0)).toBeNull();
	});

	it("the key distinguishes target and count", () => {
		const keyframes = [
			keyFor(J(1), { what: "vida" }),
			keyFor(J(2), { what: "vida" }),
			keyFor(J(1), { what: "veneno" }),
			keyFor(F, { what: "vida" }),
			keyFor(J(1), { what: "comandante", commander: 4 }),
			keyFor(J(1), { what: "comandante", commander: 5 }),
		];
		expect(new Set(keyframes).size).toBe(keyframes.length);
	});
});

describe("several targets at once", () => {
	it("tapping one adds or removes it, and at least one always remains", () => {
		let e: LifeTarget[] = [J(0)];
		e = toggleTarget(e, J(2));
		expect(e).toEqual([J(0), J(2)]);
		e = toggleTarget(e, F);
		expect(e).toHaveLength(3);
		e = toggleTarget(e, J(0));
		expect(e).toEqual([J(2), F]);
		e = toggleTarget(toggleTarget(e, J(2)), F);
		expect(e).toEqual([F]);
	});
});

describe("holding ±", () => {
	beforeEach(() => vi.useFakeTimers());
	afterEach(() => vi.useRealTimers());

	it("a short tap is a tap and does not add 10 at a time", () => {
		const length = vi.fn();
		const m = createHoldRepeater(length, 500, 350);
		m.download();
		vi.advanceTimersByTime(200);
		expect(m.upload()).toBe(true);
		vi.advanceTimersByTime(2000);
		expect(length).not.toHaveBeenCalled();
	});

	it("held, it adds at 500 ms and repeats every 350 while the finger stays", () => {
		const length = vi.fn();
		const m = createHoldRepeater(length, 500, 350);
		m.download();
		vi.advanceTimersByTime(499);
		expect(length).not.toHaveBeenCalled();
		vi.advanceTimersByTime(1);
		expect(length).toHaveBeenCalledTimes(1);
		vi.advanceTimersByTime(700);
		expect(length).toHaveBeenCalledTimes(3);
		// On release it was not a tap (no need to add 1 as well) and it stops.
		expect(m.upload()).toBe(false);
		vi.advanceTimersByTime(2000);
		expect(length).toHaveBeenCalledTimes(3);
	});

	it("cancelling leaves everything stopped", () => {
		const length = vi.fn();
		const m = createHoldRepeater(length, 500, 350);
		m.download();
		m.cancel();
		vi.advanceTimersByTime(2000);
		expect(length).not.toHaveBeenCalled();
	});
});

describe("batching the taps", () => {
	beforeEach(() => vi.useFakeTimers());
	afterEach(() => vi.useRealTimers());

	it("sends the sum for each key when they stop arriving", () => {
		const send = vi.fn();
		const notify = vi.fn();
		const a = createAccumulator(send, notify, 700);
		a.add("j0:vida", -1);
		a.add("j0:vida", -1);
		a.add("j1:vida", 10);
		expect(a.pending("j0:vida")).toBe(-2);
		vi.advanceTimersByTime(500);
		a.add("j0:vida", -1);
		vi.advanceTimersByTime(500);
		// j1's wait is over; j0 was renewed by the last tap.
		expect(send).toHaveBeenCalledTimes(1);
		expect(send).toHaveBeenCalledWith("j1:vida", 10);
		vi.advanceTimersByTime(300);
		expect(send).toHaveBeenCalledWith("j0:vida", -3);
		expect(a.pending("j0:vida")).toBe(0);
	});

	it("what is added and undone sends nothing, and flushing sends right away", () => {
		const send = vi.fn();
		const a = createAccumulator(send, () => {}, 700);
		a.add("f:vida", 1);
		a.add("f:vida", -1);
		vi.advanceTimersByTime(800);
		expect(send).not.toHaveBeenCalled();
		a.add("j2:veneno", 2);
		a.empty();
		expect(send).toHaveBeenCalledWith("j2:veneno", 2);
		vi.advanceTimersByTime(2000);
		expect(send).toHaveBeenCalledTimes(1);
	});
});

describe("shared life (2HG)", () => {
	const players = {
		0: { id: 0, life: 20, team: 1 },
		1: { id: 1, life: 20, team: 1 },
		2: { id: 2, life: 20, team: 2 },
		3: { id: 3, life: 20, team: 2 },
	};
	const shared = [
		{ id: 1, sharedLife: 30 },
		{ id: 2, sharedLife: 25 },
	];
	const apart = [
		{ id: 1, sharedLife: null },
		{ id: 2, sharedLife: null },
	];

	it("the team's is shown", () => {
		expect(lifeOf(players[1], shared)).toBe(30);
		expect(lifeOf(players[3], shared)).toBe(25);
		expect(lifeOf(players[1], apart)).toBe(20);
		expect(lifeOf({ id: 9, life: 7, team: null }, shared)).toBe(7);
	});

	it("the two chosen teammates are a single life target", () => {
		const life = { what: "vida" } as const;
		expect(countedTargets([J(1), J(0), J(3)], life, players, shared)).toEqual([J(0), J(2)]);
		expect(countedTargets([J(1), J(0)], life, players, apart)).toEqual([J(1), J(0)]);
		// Poison is individual even though they share life.
		expect(countedTargets([J(1), J(0)], { what: "veneno" }, players, shared)).toEqual([J(1), J(0)]);
		expect(countedTargets([F, J(1)], life, players, shared)).toEqual([F, J(0)]);
	});
});
