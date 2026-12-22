import { describe, expect, it } from "vitest";
import type { Action } from "@/bindings/Action";
import type { Event } from "@/bindings/Event";
import { eventSound, SOUND_GROUP } from "../sounds";

const action = (a: Action, actor = 0): Event => ({
	seq: 1,
	tMs: 0,
	actor: { type: "player", id: actor },
	change: { type: "action", action: a },
});
const handleMove = (zone: "battlefield" | "hand"): Action => ({
	type: "move",
	cards: [1],
	to: { zone: { type: "owned", zone }, player: null, position: { type: "top" } } as never,
	how: null,
});

describe("sound of each event", () => {
	it("cards: draw, shuffle, tap and play", () => {
		expect(eventSound(action({ type: "draw", n: 1 }), 0, 0)).toBe("draw");
		expect(eventSound(action({ type: "shuffle" }), 0, 0)).toBe("shuffle");
		expect(eventSound(action({ type: "tap", cards: [1], tapped: true }), 0, 0)).toBe("tap");
		expect(eventSound(action(handleMove("battlefield")), 0, 0)).toBe("play");
		expect(eventSound(action(handleMove("hand")), 0, 0)).toBe("move");
	});
	it("turning a card over sounds, whichever way it is done", () => {
		expect(eventSound(action({ type: "faceDown", cards: [1], value: true }), 0, 0)).toBe("flip");
		expect(eventSound(action({ type: "switchFace", card: 1 }), 0, 0)).toBe("flip");
		expect(eventSound(action({ type: "revealTop", n: 1 }), 0, 0)).toBe("flip");
	});
	it("passing the turn sounds different if it comes to me", () => {
		expect(eventSound(action({ type: "passTurn" }), 0, 0)).toBe("yourTurn");
		expect(eventSound(action({ type: "passTurn" }), 0, 1)).toBe("turn");
		expect(eventSound(action({ type: "passTurn" }), null, 1)).toBe("turn");
	});
	it("my messages make no sound for me, other people's do", () => {
		const chat: Action = { type: "chat", text: "hola" };
		expect(eventSound(action(chat, 0), 0, 0)).toBeNull();
		expect(eventSound(action(chat, 1), 0, 0)).toBe("chat");
		expect(eventSound(action({ type: "quickNotice", kind: "ok" }, 1), 0, 0)).toBe("chat");
	});
	it("everything else is silent and another game shuffles", () => {
		expect(eventSound(action({ type: "life", player: 0, delta: 1 }), 0, 0)).toBeNull();
		const other: Event = {
			...action({ type: "draw", n: 1 }),
			change: { type: "restore", undone: null },
		};
		expect(eventSound(other, 0, 0)).toBe("shuffle");
		const undo: Event = { ...other, change: { type: "restore", undone: 3 } };
		expect(eventSound(undo, 0, 0)).toBeNull();
	});
	it("every sound belongs to a switch", () => {
		for (const g of Object.values(SOUND_GROUP)) {
			expect(["cards", "turn", "chat"]).toContain(g);
		}
	});
});
