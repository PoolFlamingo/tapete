import { describe, expect, it } from "vitest";
import {
	boardDeck,
	handHiddenByTurn,
	nextToRespond,
	shownToEveryone,
	showsIt,
	whoResponds,
} from "../privacy";

const table = (active: number, mulligan = false, seats = [0, 1]) =>
	({
		seats: seats,
		general: { turn: { active: active }, mulligan: mulligan ? {} : null },
		players: {},
	}) as never;

describe("the hand in a local game", () => {
	it("only the hand of whoever has the turn is visible", () => {
		expect(handHiddenByTurn(table(0), 0, false)).toBe(false);
		expect(handHiddenByTurn(table(0), 1, false)).toBe(true);
	});
	it("with the mulligan in progress, everyone sees their own", () => {
		expect(handHiddenByTurn(table(0, true), 1, false)).toBe(false);
	});
	it("a hand revealed to everyone is not covered", () => {
		const m = { ...(table(0) as object), players: { 1: { handRevealed: true } } } as never;
		expect(handHiddenByTurn(m, 1, false)).toBe(false);
	});
	it("of a covered hand, the cards shown to everyone stay in sight", () => {
		const cards = { 4: { revealed: false }, 5: { revealed: true } } as never;
		expect(shownToEveryone([4, 5, 6], cards)).toEqual([5]);
	});
	it("in solitaire or over the network nothing is hidden", () => {
		expect(handHiddenByTurn(table(0, false, [0]), 0, false)).toBe(false);
		expect(handHiddenByTurn(table(0), 1, true)).toBe(false);
	});
});

describe("the playmat of each board", () => {
	it("in a local game, that of its seat's deck", () => {
		expect(boardDeck(["to", "b"], [0, 1], 1)).toBe("b");
		expect(boardDeck(["to", "b"], [0, 1], 0)).toBe("to");
	});
	it("over the network, only your own (the others' arrive empty), whether host or guest", () => {
		// The host (seat 0).
		expect(boardDeck(["to", ""], [0, 1], 0)).toBe("to");
		expect(boardDeck(["to", ""], [0, 1], 1)).toBeNull();
		// A guest (seat 1).
		expect(boardDeck(["", "b"], [0, 1], 1)).toBe("b");
		expect(boardDeck(["", "b"], [0, 1], 0)).toBeNull();
		expect(boardDeck(["", "b"], [0, 1], 5)).toBeNull();
	});
});

describe("responding outside your turn", () => {
	it("the curtain uncovers only the responder's hand", () => {
		expect(handHiddenByTurn(table(0), 1, false, 1)).toBe(false);
		expect(handHiddenByTurn(table(0), 1, false, 0)).toBe(true);
		expect(handHiddenByTurn(table(0), 1, false, null)).toBe(true);
	});

	const together = (active: number, eliminatedIds: number[] = []) =>
		({
			seats: [0, 1, 2, 3],
			general: { turn: { active: active } },
			players: Object.fromEntries(
				[0, 1, 2, 3].map((j) => [j, { eliminated: eliminatedIds.includes(j) ? {} : null }]),
			),
		}) as never;

	it("the others respond, in table order starting from the turn player", () => {
		expect(whoResponds(together(0))).toEqual([1, 2, 3]);
		expect(whoResponds(together(2))).toEqual([3, 0, 1]);
	});
	it("eliminated players do not respond", () => {
		expect(whoResponds(together(0, [1, 3]))).toEqual([2]);
	});
	it("without a turn there is nobody to respond", () => {
		expect(whoResponds({ seats: [0, 1], general: null, players: {} } as never)).toEqual([]);
	});
});

describe("the respond shortcut with several players", () => {
	const table4 = (me: number, active = 0) =>
		({
			me: me,
			seats: [0, 1, 2, 3],
			general: { turn: { active: active } },
			players: Object.fromEntries([0, 1, 2, 3].map((j) => [j, { eliminated: null }])),
		}) as never;

	it("from the turn player goes to the first one who can respond", () => {
		expect(nextToRespond(table4(0))).toBe(1);
	});
	it("from one responder moves to the next and, after the last, returns to the turn", () => {
		expect(nextToRespond(table4(1))).toBe(2);
		expect(nextToRespond(table4(3))).toBe(0);
		expect(nextToRespond(table4(0, 2))).toBe(1);
		expect(nextToRespond(table4(1, 2))).toBe(2);
	});
});

describe("who shows or covers a card (like `resolve::shows_it`)", () => {
	const m = (everyone = false) =>
		({ me: 0, options: { everyoneTouchesEverything: everyone } }) as never;
	const card = (zone: string, player: number, extra: Record<string, unknown> = {}) =>
		({
			zone: { type: "owned", zone: zone, player: player },
			owner: player,
			controller: player,
			faceDown: false,
			...extra,
		}) as never;
	it("the one in my hand, me; the one in someone else's hand, even if shown to me, no", () => {
		expect(showsIt(m(), card("hand", 0))).toBe(true);
		expect(showsIt(m(), card("hand", 1))).toBe(false);
	});
	it("the face-down one on the battlefield, whoever controls it", () => {
		expect(showsIt(m(), card("battlefield", 1, { faceDown: true }))).toBe(false);
		expect(showsIt(m(), card("battlefield", 1, { faceDown: true, controller: 0 }))).toBe(true);
	});
	it("with «everyone touches everything», anyone", () => {
		expect(showsIt(m(true), card("hand", 1))).toBe(true);
	});
});
