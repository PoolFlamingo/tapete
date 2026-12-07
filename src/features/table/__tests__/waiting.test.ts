import { describe, expect, it } from "vitest";
import { effectFor } from "../effects";
import { waitingFor } from "../waiting";

let n = 0;
const act = (who: number, action: unknown) =>
	({
		seq: ++n,
		actor: { type: "player", id: who },
		tMs: n,
		change: { type: "action", action },
	}) as never;
const notice = (who: number, kind: string) => act(who, { type: "quickNotice", kind });
const cast = (who: number) =>
	act(who, {
		type: "move",
		cards: [1],
		to: { zone: { type: "common", zone: "stack" }, player: null, position: "top" },
	});

describe("waitingFor", () => {
	it("the player whose turn it is, if nobody said anything", () => {
		expect(waitingFor([], 2)).toBe(2);
		expect(waitingFor([act(2, { type: "tap", cards: [1], tapped: true })], 2)).toBe(2);
	});
	it("whoever said they are responding or asked to wait", () => {
		expect(waitingFor([notice(1, "responding")], 0)).toBe(1);
		expect(waitingFor([notice(1, "letMeThink"), notice(2, "wait")], 0)).toBe(2);
	});
	it("it goes back to the turn's player when the turn passes or a new spell comes", () => {
		expect(waitingFor([notice(1, "responding"), act(0, { type: "passTurn" })], 2)).toBe(2);
		expect(waitingFor([notice(1, "responding"), cast(2)], 0)).toBe(0);
	});
	it("a notice that is not about waiting does not count", () => {
		expect(waitingFor([notice(1, "goodGame")], 0)).toBe(0);
	});
});

describe("the stack effect", () => {
	it("a cast or an ability on the stack, not a move to another zone", () => {
		expect(effectFor(cast(1))).toEqual({ kind: "stack", player: 1 });
		expect(effectFor(act(1, { type: "abilityOnStack", card: 3, text: "" }))).toEqual({
			kind: "stack",
			player: 1,
		});
		expect(
			effectFor(
				act(1, {
					type: "move",
					cards: [1],
					to: { zone: { type: "owned", zone: "graveyard" }, player: null, position: "top" },
				}),
			),
		).toBeNull();
	});
});
