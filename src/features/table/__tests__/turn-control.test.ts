import { describe, expect, it } from "vitest";
import type { Action } from "@/bindings/Action";
import { othersBattlefield } from "../privacy";
import {
	actingSeat,
	controlledTurn,
	forControlledTurn,
	mayEndControl,
	turnTakenFromMe,
} from "../turn-control-logic";

/** Me (0) looking at `watching`; player 1 has the turn, controlled by `controller`. */
const table = (controller: number | null, watching: number | null = null, me = 0) =>
	({
		me: me,
		watching: watching,
		general: { turn: { active: 1, controller: controller ?? undefined } },
	}) as never;

const tap: Action = { type: "tap", cards: [5], tapped: true };

describe("controlling another player's turn (Mindslaver, Emrakul)", () => {
	it("only the controller of the turn under way controls it", () => {
		expect(controlledTurn(table(0))).toBe(1);
		expect(controlledTurn(table(2))).toBeNull();
		expect(controlledTurn(table(null))).toBeNull();
		// The active player does not control their own turn through this.
		expect(controlledTurn(table(1, null, 1))).toBeNull();
	});
	it("on their board I play as them; on mine, as myself", () => {
		expect(actingSeat(table(0, 1))).toBe(1);
		expect(actingSeat(table(0, null))).toBe(0);
		expect(actingSeat(table(null, 1))).toBe(0);
	});
	it("what I do on their board goes in their name", () => {
		expect(forControlledTurn(table(0, 1), tap)).toEqual({
			type: "perPlayer",
			player: 1,
			action: tap,
		});
		expect(forControlledTurn(table(0, null), tap)).toEqual(tap);
		expect(forControlledTurn(table(null, 1), tap)).toEqual(tap);
	});
	it("passing their turn goes in their name from any board", () => {
		const pass: Action = { type: "passTurn" };
		expect(forControlledTurn(table(0, null), pass)).toEqual({
			type: "perPlayer",
			player: 1,
			action: pass,
		});
	});
	it("chat, notes, undo and what is already for someone are mine", () => {
		for (const a of [
			{ type: "chat", text: "hi" },
			{ type: "undo", until: null },
			{ type: "addNote", text: "x", temporary: false, private: false },
			{ type: "perPlayer", player: 1, action: { type: "draw", n: 1 } },
			{ type: "controlTurn", player: 1, mode: "end" },
		] as Action[]) {
			expect(forControlledTurn(table(0, 1), a)).toEqual(a);
		}
	});
	it("their protected battlefield opens to me while I play as them", () => {
		const options = { othersBattlefieldProtected: true };
		const card = {
			zone: { type: "owned", player: 1, zone: "battlefield" },
			controller: 1,
		} as never;
		const m = (watching: number | null) =>
			({ ...(table(0, watching) as object), options }) as never;
		expect(othersBattlefield(m(1), card)).toBe(false);
		expect(othersBattlefield(m(null), card)).toBe(true);
	});
	it("online only the player or the controller end it; at a local table, anyone", () => {
		const online = { othersBattlefieldProtected: true, everyoneTouchesEverything: false };
		expect(mayEndControl({ me: 2, options: online } as never, 1, 0)).toBe(false);
		expect(mayEndControl({ me: 1, options: online } as never, 1, 0)).toBe(true);
		expect(mayEndControl({ me: 0, options: online } as never, 1, 0)).toBe(true);
		expect(
			mayEndControl({ me: 2, options: { othersBattlefieldProtected: false } } as never, 1, 0),
		).toBe(true);
	});
	it("online, whoever's turn is controlled is not offered «Pass turn»", () => {
		const m = (protectedField: boolean, controller: number | null) =>
			({
				me: 1,
				options: { othersBattlefieldProtected: protectedField },
				general: { turn: { active: 1, controller: controller ?? undefined } },
			}) as never;
		expect(turnTakenFromMe(m(true, 0))).toBe(true);
		expect(turnTakenFromMe(m(true, null))).toBe(false);
		expect(turnTakenFromMe(m(false, 0))).toBe(false);
	});
});
