import { describe, expect, it, vi } from "vitest";
import {
	announce,
	arrivedInHand,
	effectFor,
	emitEffect,
	lifeChanges,
	onEffect,
	shownLife,
} from "../effects";

const action = {
	actor: { type: "player", id: 0 },
	change: { type: "action", action: { type: "life", player: 0, delta: -3 } },
} as never;
const restore = { change: { type: "restore", undone: null } } as never;

const table = (lives: number[], shared?: number) => ({
	players: Object.fromEntries(
		lives.map((life, id) => [id, { life, team: shared === undefined ? null : 7 }]),
	),
	general: {
		teams: shared === undefined ? [] : [{ id: 7, name: "", color: "", sharedLife: shared }],
	},
});

describe("lifeChanges", () => {
	it("says who changed and by how much", () => {
		expect(lifeChanges(table([20, 20]), table([17, 20]), action)).toEqual([
			{ player: 0, delta: -3 },
		]);
	});
	it("covers an effect on everyone (drain, life to all)", () => {
		expect(lifeChanges(table([20, 20, 20]), table([19, 21, 19]), action)).toEqual([
			{ player: 0, delta: -1 },
			{ player: 1, delta: 1 },
			{ player: 2, delta: -1 },
		]);
	});
	it("an undo is not announced as damage", () => {
		expect(lifeChanges(table([20]), table([25]), restore)).toEqual([]);
	});
	it("reads the shared life of the team", () => {
		const before = table([40, 40], 40);
		const after = table([40, 40], 36);
		expect(shownLife(after, 0)).toBe(36);
		expect(lifeChanges(before, after, action)).toEqual([
			{ player: 0, delta: -4 },
			{ player: 1, delta: -4 },
		]);
	});
	it("nothing if the number is the same", () => {
		expect(lifeChanges(table([20, 20]), table([20, 20]), action)).toEqual([]);
	});
});

describe("the bus", () => {
	it("announces to whoever listens and stops when they unsubscribe", () => {
		const fn = vi.fn();
		const off = onEffect(fn);
		announce(table([20, 20]), table([18, 20]), action);
		expect(fn).toHaveBeenCalledWith(
			expect.objectContaining({ kind: "life", player: 0, delta: -2, total: 18 }),
		);
		off();
		emitEffect({ kind: "life", player: 1, delta: 1, total: 21, seq: 1, actor: null, turn: null });
		expect(fn).toHaveBeenCalledTimes(1);
	});
});

describe("effectFor", () => {
	const by = (id: number, a: unknown) =>
		({ actor: { type: "player", id }, change: { type: "action", action: a } }) as never;
	it("draw, shuffle and untap everything, with whoever does it", () => {
		expect(effectFor(by(1, { type: "draw", n: 3 }))).toEqual({
			kind: "draw",
			player: 1,
			n: 3,
			cards: [],
		});
		expect(effectFor(by(2, { type: "shuffle" }))).toEqual({ kind: "shuffle", player: 2 });
		expect(effectFor(by(0, { type: "untapAll" }))).toEqual({
			kind: "untapAll",
			player: 0,
			cards: [],
		});
	});
	it("an action done for another goes for that player", () => {
		const a = { type: "perPlayer", player: 3, action: { type: "draw", n: 1 } };
		expect(effectFor(by(0, a))).toEqual({ kind: "draw", player: 3, n: 1, cards: [] });
	});
	it("the table's events (turn helpers) go for whoever has the turn", () => {
		const ev = {
			actor: { type: "table" },
			change: { type: "action", action: { type: "untapAll" } },
		};
		expect(effectFor(ev as never, 2)).toEqual({ kind: "untapAll", player: 2, cards: [] });
		expect(effectFor(ev as never, null)).toBeNull();
	});
	it("a restore gives nothing, nor does drawing zero or another action", () => {
		expect(
			effectFor({
				actor: { type: "player", id: 0 },
				change: { type: "restore", undone: null },
			} as never),
		).toBeNull();
		expect(effectFor(by(0, { type: "draw", n: 0 }))).toBeNull();
		expect(effectFor(by(0, { type: "tap", cards: [1], tapped: true }))).toBeNull();
	});
});

describe("arrivedInHand", () => {
	const hand = (player: number) => ({ type: "owned", player, zone: "hand" }) as never;
	const lib = (player: number) => ({ type: "owned", player, zone: "library" }) as never;
	it("only the cards that were not in that hand before", () => {
		const before = { 1: { zone: hand(0) }, 2: { zone: lib(0) } };
		const patch = [
			{ id: 1, zone: hand(0) },
			{ id: 2, zone: hand(0) },
			{ id: 3, zone: hand(0) },
			{ id: 4, zone: hand(1) },
		];
		expect(arrivedInHand(0, before, patch)).toEqual([2, 3]);
	});
});
