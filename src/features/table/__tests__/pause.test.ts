import { describe, expect, it } from "vitest";
import type { Action } from "@/bindings/Action";
import { blockedByPause, isPaused } from "../pause-logic";
import { undoableLines } from "../undo-logic";

const paused = { paused: true, end: null };
const draw: Action = { type: "draw", n: 1 };

describe("the game paused", () => {
	it("stops every play, also undoing and what is done for another player", () => {
		const plays: Action[] = [
			draw,
			{ type: "tap", cards: [1], tapped: true },
			{ type: "passTurn" },
			{ type: "undo", until: null },
			{ type: "redo" },
			{ type: "perPlayer", player: 1, action: draw },
		];
		for (const a of plays) {
			expect(blockedByPause(paused, a)).toBe(true);
			expect(blockedByPause({ paused: false, end: null }, a)).toBe(false);
		}
	});

	it("lets it be resumed, talked about and ended", () => {
		const others: Action[] = [
			{ type: "pause", value: false },
			{ type: "chat", text: "!" },
			{ type: "stopLooking", from: 0 },
			{ type: "restart" },
		];
		for (const a of others) expect(blockedByPause(paused, a)).toBe(false);
	});

	it("is over once the game has ended", () => {
		const end = { winners: [0], how: "combat", note: "" } as never;
		expect(isPaused({ paused: true, end })).toBe(false);
		expect(isPaused(null)).toBe(false);
	});

	it("is not a line to undo to", () => {
		const line = (seq: number, id: number, action: Action) =>
			({ seq, actor: { type: "player", id }, change: { type: "action", action } }) as never;
		const log = [line(1, 0, draw), line(2, 1, { type: "pause", value: true })];
		expect([...undoableLines(log, 0, true)]).toEqual([1]);
	});
});
