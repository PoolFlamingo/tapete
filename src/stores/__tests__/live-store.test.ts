import { beforeEach, describe, expect, it } from "vitest";
import {
	CARD_MS,
	CURSOR_MS,
	DROP_MS,
	dropStillHolds,
	ghostCards,
	isInFlight,
	type Origin,
	originOf,
	PING_MS,
	useLive,
} from "../live-store";

const base = { tablero: 0, x: 10, y: 20 };

describe("live-store", () => {
	beforeEach(() => useLive.getState().limpiar());

	it("each player has a single ghost, the latest", () => {
		const v = useLive.getState();
		v.fantasma(1, { ...base, carta: 5 }, 100);
		v.fantasma(1, { ...base, carta: 5, x: 99 }, 120);
		expect(Object.keys(useLive.getState().fantasmas)).toEqual(["1"]);
		expect(useLive.getState().fantasmas[1]?.x).toBe(99);
	});

	it("a dragged card expires before a still cursor", () => {
		const v = useLive.getState();
		v.fantasma(1, { ...base, carta: 5 }, 0);
		v.fantasma(2, { ...base, carta: null }, 0);
		v.purgar(CARD_MS + 1);
		expect(Object.keys(useLive.getState().fantasmas)).toEqual(["2"]);
		v.purgar(CURSOR_MS + 1);
		expect(useLive.getState().fantasmas).toEqual({});
	});

	it("a ping's ring lasts two seconds", () => {
		const v = useLive.getState();
		v.senal(1, 7, null, 1000);
		expect(useLive.getState().senales).toHaveLength(1);
		v.purgar(1000 + PING_MS - 1);
		expect(useLive.getState().senales).toHaveLength(1);
		v.purgar(1000 + PING_MS + 1);
		expect(useLive.getState().senales).toHaveLength(0);
	});

	it("purging with nothing to remove does not change the state (no re-render)", () => {
		const v = useLive.getState();
		v.fantasma(1, { ...base, carta: null }, 0);
		const before = useLive.getState().fantasmas;
		v.purgar(10);
		expect(useLive.getState().fantasmas).toBe(before);
	});

	describe("what is in flight", () => {
		const placement = (x: number): Origin => ({ zona: "campo", x, y: 0 });

		it("a card someone else is dragging (the first or the extra ones) is in flight", () => {
			useLive.getState().fantasma(1, { ...base, carta: 5, mas: [6, 7] }, 0);
			const s = useLive.getState();
			expect(ghostCards(s.fantasmas[1])).toEqual([5, 6, 7]);
			for (const id of [5, 6, 7]) expect(isInFlight(s, id, () => placement(0))).toBe(true);
			expect(isInFlight(s, 8, () => placement(0))).toBe(false);
		});

		it("on drop it stays hidden in its old spot, and stops being so when it moves", () => {
			const v = useLive.getState();
			v.fantasma(1, { ...base, carta: 5, mas: [6] }, 0, { 5: placement(1), 6: placement(2) });
			// Dropped: only the cursor remains.
			v.fantasma(1, { ...base, carta: null }, 50);
			const s = useLive.getState();
			expect(isInFlight(s, 5, () => placement(1))).toBe(true);
			expect(isInFlight(s, 6, () => placement(2))).toBe(true);
			// The move arrived: it is already somewhere else.
			expect(isInFlight(s, 5, () => placement(900))).toBe(false);
		});

		it("what was dropped expires if the move does not arrive", () => {
			const v = useLive.getState();
			v.fantasma(1, { ...base, carta: 5 }, 0, { 5: placement(1) });
			v.fantasma(1, { ...base, carta: null }, 10);
			v.purgar(10 + DROP_MS - 1);
			expect(isInFlight(useLive.getState(), 5, () => placement(1))).toBe(true);
			v.purgar(10 + DROP_MS + 1);
			expect(isInFlight(useLive.getState(), 5, () => placement(1))).toBe(false);
		});

		it("my just-dropped cards are also hidden until they move", () => {
			const v = useLive.getState();
			v.soltar({ 3: placement(4) }, 0);
			expect(isInFlight(useLive.getState(), 3, () => placement(4))).toBe(true);
			expect(isInFlight(useLive.getState(), 3, () => placement(5))).toBe(false);
		});

		it("the old spot is the one from the first time it is seen being dragged", () => {
			const v = useLive.getState();
			v.fantasma(1, { ...base, carta: 5 }, 0, { 5: placement(1) });
			v.fantasma(1, { ...base, carta: 5, x: 50 }, 20, { 5: placement(50) });
			expect(useLive.getState().fantasmas[1].origenes[5]).toEqual(placement(1));
		});

		it("what someone else drops remembers where they dropped it, to paint it there until it arrives", () => {
			const v = useLive.getState();
			const c = { zona: "campo", pos: { x: 1, y: 0 } };
			v.fantasma(1, { tablero: 2, carta: 5, x: 700, y: 300 }, 0, { 5: originOf(c) });
			v.fantasma(1, { tablero: 2, carta: null, x: 710, y: 310 }, 40);
			const dropped = useLive.getState().soltadas[5];
			expect(dropped.donde).toEqual({ tablero: 2, x: 700, y: 300 });
			expect(dropStillHolds(dropped, c)).toBe(true);
			expect(dropStillHolds(dropped, { zona: "campo", pos: { x: 9, y: 9 } })).toBe(false);
		});
	});
});
