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

const J = (id: number): LifeTarget => ({ tipo: "jugador", id });
const F: LifeTarget = { tipo: "fantasma" };

describe("the action for each count", () => {
	it("is the same one the board counters send today", () => {
		expect(actionFor(J(2), { que: "vida" }, -3)).toEqual({ que: "vida", jugador: 2, delta: -3 });
		expect(actionFor(F, { que: "vida" }, 5)).toEqual({ que: "vidaFantasma", delta: 5 });
		const other: LifeTarget = { tipo: "otroFantasma", i: 2 };
		expect(actionFor(other, { que: "vida" }, -2)).toEqual({
			que: "vidaOtroFantasma",
			fantasma: 2,
			delta: -2,
		});
		expect(actionFor(other, { que: "veneno" }, 1)).toEqual({
			que: "venenoOtroFantasma",
			fantasma: 2,
			delta: 1,
		});
		expect(actionFor(other, { que: "comandante", comandante: 7 }, 3)).toEqual({
			que: "danoComandanteOtroFantasma",
			fantasma: 2,
			comandante: 7,
			delta: 3,
		});
		expect(sameTarget(other, { tipo: "otroFantasma", i: 2 })).toBe(true);
		expect(sameTarget(other, { tipo: "otroFantasma", i: 0 })).toBe(false);
		expect(sameTarget(other, F)).toBe(false);
		expect(actionFor(J(1), { que: "veneno" }, 1)).toEqual({ que: "veneno", jugador: 1, delta: 1 });
		expect(actionFor(F, { que: "veneno" }, -1)).toEqual({ que: "venenoFantasma", delta: -1 });
		expect(actionFor(J(0), { que: "comandante", comandante: 7 }, 2, 4)).toEqual({
			que: "danoComandante",
			jugador: 0,
			comandante: 7,
			delta: 2,
		});
		expect(actionFor(F, { que: "comandante", comandante: 7 }, 2)).toEqual({
			que: "danoComandanteFantasma",
			comandante: 7,
			delta: 2,
		});
	});

	it("commander damage never goes below 0 and with no change sends nothing", () => {
		const c = { que: "comandante", comandante: 7 } as const;
		expect(actionFor(J(0), c, -10, 3)).toEqual({
			que: "danoComandante",
			jugador: 0,
			comandante: 7,
			delta: -3,
		});
		expect(actionFor(J(0), c, -1, 0)).toBeNull();
		expect(actionFor(J(0), { que: "vida" }, 0)).toBeNull();
	});

	it("the key distinguishes target and count", () => {
		const keyframes = [
			keyFor(J(1), { que: "vida" }),
			keyFor(J(2), { que: "vida" }),
			keyFor(J(1), { que: "veneno" }),
			keyFor(F, { que: "vida" }),
			keyFor(J(1), { que: "comandante", comandante: 4 }),
			keyFor(J(1), { que: "comandante", comandante: 5 }),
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
		m.bajar();
		vi.advanceTimersByTime(200);
		expect(m.subir()).toBe(true);
		vi.advanceTimersByTime(2000);
		expect(length).not.toHaveBeenCalled();
	});

	it("held, it adds at 500 ms and repeats every 350 while the finger stays", () => {
		const length = vi.fn();
		const m = createHoldRepeater(length, 500, 350);
		m.bajar();
		vi.advanceTimersByTime(499);
		expect(length).not.toHaveBeenCalled();
		vi.advanceTimersByTime(1);
		expect(length).toHaveBeenCalledTimes(1);
		vi.advanceTimersByTime(700);
		expect(length).toHaveBeenCalledTimes(3);
		// On release it was not a tap (no need to add 1 as well) and it stops.
		expect(m.subir()).toBe(false);
		vi.advanceTimersByTime(2000);
		expect(length).toHaveBeenCalledTimes(3);
	});

	it("cancelling leaves everything stopped", () => {
		const length = vi.fn();
		const m = createHoldRepeater(length, 500, 350);
		m.bajar();
		m.cancelar();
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
		a.sumar("j0:vida", -1);
		a.sumar("j0:vida", -1);
		a.sumar("j1:vida", 10);
		expect(a.pendiente("j0:vida")).toBe(-2);
		vi.advanceTimersByTime(500);
		a.sumar("j0:vida", -1);
		vi.advanceTimersByTime(500);
		// j1's wait is over; j0 was renewed by the last tap.
		expect(send).toHaveBeenCalledTimes(1);
		expect(send).toHaveBeenCalledWith("j1:vida", 10);
		vi.advanceTimersByTime(300);
		expect(send).toHaveBeenCalledWith("j0:vida", -3);
		expect(a.pendiente("j0:vida")).toBe(0);
	});

	it("what is added and undone sends nothing, and flushing sends right away", () => {
		const send = vi.fn();
		const a = createAccumulator(send, () => {}, 700);
		a.sumar("f:vida", 1);
		a.sumar("f:vida", -1);
		vi.advanceTimersByTime(800);
		expect(send).not.toHaveBeenCalled();
		a.sumar("j2:veneno", 2);
		a.vaciar();
		expect(send).toHaveBeenCalledWith("j2:veneno", 2);
		vi.advanceTimersByTime(2000);
		expect(send).toHaveBeenCalledTimes(1);
	});
});

describe("shared life (2HG)", () => {
	const players = {
		0: { id: 0, vida: 20, equipo: 1 },
		1: { id: 1, vida: 20, equipo: 1 },
		2: { id: 2, vida: 20, equipo: 2 },
		3: { id: 3, vida: 20, equipo: 2 },
	};
	const shared = [
		{ id: 1, vidaCompartida: 30 },
		{ id: 2, vidaCompartida: 25 },
	];
	const apart = [
		{ id: 1, vidaCompartida: null },
		{ id: 2, vidaCompartida: null },
	];

	it("the team's is shown", () => {
		expect(lifeOf(players[1], shared)).toBe(30);
		expect(lifeOf(players[3], shared)).toBe(25);
		expect(lifeOf(players[1], apart)).toBe(20);
		expect(lifeOf({ id: 9, vida: 7, equipo: null }, shared)).toBe(7);
	});

	it("the two chosen teammates are a single life target", () => {
		const life = { que: "vida" } as const;
		expect(countedTargets([J(1), J(0), J(3)], life, players, shared)).toEqual([J(0), J(2)]);
		expect(countedTargets([J(1), J(0)], life, players, apart)).toEqual([J(1), J(0)]);
		// Poison is individual even though they share life.
		expect(countedTargets([J(1), J(0)], { que: "veneno" }, players, shared)).toEqual([J(1), J(0)]);
		expect(countedTargets([F, J(1)], life, players, shared)).toEqual([F, J(0)]);
	});
});
