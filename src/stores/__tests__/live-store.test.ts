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

const base = { board: 0, x: 10, y: 20 };

describe("live-store", () => {
	beforeEach(() => useLive.getState().clear());

	it("each player has a single ghost, the latest", () => {
		const v = useLive.getState();
		v.ghost(1, { ...base, card: 5 }, 100);
		v.ghost(1, { ...base, card: 5, x: 99 }, 120);
		expect(Object.keys(useLive.getState().ghosts)).toEqual(["1"]);
		expect(useLive.getState().ghosts[1]?.x).toBe(99);
	});

	it("a dragged card expires before a still cursor", () => {
		const v = useLive.getState();
		v.ghost(1, { ...base, card: 5 }, 0);
		v.ghost(2, { ...base, card: null }, 0);
		v.purge(CARD_MS + 1);
		expect(Object.keys(useLive.getState().ghosts)).toEqual(["2"]);
		v.purge(CURSOR_MS + 1);
		expect(useLive.getState().ghosts).toEqual({});
	});

	it("a ping's ring lasts two seconds", () => {
		const v = useLive.getState();
		v.signal(1, 7, null, 1000);
		expect(useLive.getState().signals).toHaveLength(1);
		v.purge(1000 + PING_MS - 1);
		expect(useLive.getState().signals).toHaveLength(1);
		v.purge(1000 + PING_MS + 1);
		expect(useLive.getState().signals).toHaveLength(0);
	});

	it("purging with nothing to remove does not change the state (no re-render)", () => {
		const v = useLive.getState();
		v.ghost(1, { ...base, card: null }, 0);
		const before = useLive.getState().ghosts;
		v.purge(10);
		expect(useLive.getState().ghosts).toBe(before);
	});

	describe("what is in flight", () => {
		const placement = (x: number): Origin => ({ zone: "battlefield", x, y: 0 });

		it("a card someone else is dragging (the first or the extra ones) is in flight", () => {
			useLive.getState().ghost(1, { ...base, card: 5, mas: [6, 7] }, 0);
			const s = useLive.getState();
			expect(ghostCards(s.ghosts[1])).toEqual([5, 6, 7]);
			for (const id of [5, 6, 7]) expect(isInFlight(s, id, () => placement(0))).toBe(true);
			expect(isInFlight(s, 8, () => placement(0))).toBe(false);
		});

		it("on drop it stays hidden in its old spot, and stops being so when it moves", () => {
			const v = useLive.getState();
			v.ghost(1, { ...base, card: 5, mas: [6] }, 0, { 5: placement(1), 6: placement(2) });
			// Dropped: only the cursor remains.
			v.ghost(1, { ...base, card: null }, 50);
			const s = useLive.getState();
			expect(isInFlight(s, 5, () => placement(1))).toBe(true);
			expect(isInFlight(s, 6, () => placement(2))).toBe(true);
			// The move arrived: it is already somewhere else.
			expect(isInFlight(s, 5, () => placement(900))).toBe(false);
		});

		it("what was dropped expires if the move does not arrive", () => {
			const v = useLive.getState();
			v.ghost(1, { ...base, card: 5 }, 0, { 5: placement(1) });
			v.ghost(1, { ...base, card: null }, 10);
			v.purge(10 + DROP_MS - 1);
			expect(isInFlight(useLive.getState(), 5, () => placement(1))).toBe(true);
			v.purge(10 + DROP_MS + 1);
			expect(isInFlight(useLive.getState(), 5, () => placement(1))).toBe(false);
		});

		it("my just-dropped cards are also hidden until they move", () => {
			const v = useLive.getState();
			v.drop({ 3: placement(4) }, 0);
			expect(isInFlight(useLive.getState(), 3, () => placement(4))).toBe(true);
			expect(isInFlight(useLive.getState(), 3, () => placement(5))).toBe(false);
		});

		it("the old spot is the one from the first time it is seen being dragged", () => {
			const v = useLive.getState();
			v.ghost(1, { ...base, card: 5 }, 0, { 5: placement(1) });
			v.ghost(1, { ...base, card: 5, x: 50 }, 20, { 5: placement(50) });
			expect(useLive.getState().ghosts[1].origins[5]).toEqual(placement(1));
		});

		it("what someone else drops remembers where they dropped it, to paint it there until it arrives", () => {
			const v = useLive.getState();
			const c = { zone: "battlefield", pos: { x: 1, y: 0 } };
			v.ghost(1, { board: 2, card: 5, x: 700, y: 300 }, 0, { 5: originOf(c) });
			v.ghost(1, { board: 2, card: null, x: 710, y: 310 }, 40);
			const dropped = useLive.getState().dropped[5];
			expect(dropped.where).toEqual({ board: 2, x: 700, y: 300 });
			expect(dropStillHolds(dropped, c)).toBe(true);
			expect(dropStillHolds(dropped, { zone: "battlefield", pos: { x: 9, y: 9 } })).toBe(false);
		});
	});
});
