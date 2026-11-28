import { describe, expect, it } from "vitest";
import type { Event } from "@/bindings/Event";
import {
	chatMessages,
	communicationKey,
	eventMessage,
	FRIENDLY_MESSAGES,
	PINGS,
	pingAfterChoosing,
	QUICK_MESSAGES,
	quickMessageText,
} from "../chat-logic";
import { SHORTCUTS } from "../shortcuts";

const ev = (seq: number, id: number, change: Event["change"]): Event => ({
	seq,
	tMs: seq * 1000,
	actor: { type: "player", id },
	change: change,
});
const chat = (seq: number, id: number, text: string) =>
	ev(seq, id, { type: "action", action: { type: "chat", text: text } });

describe("chat messages", () => {
	const log: Event[] = [
		chat(1, 0, "hola"),
		ev(2, 1, { type: "action", action: { type: "quickNotice", kind: "wait" } }),
		ev(3, 1, { type: "action", action: { type: "draw", n: 1 } }),
		chat(4, 2, "ruido"),
		{ ...chat(5, 0, "de la mesa"), actor: { type: "table" } },
	];
	it("only chat and player quick messages show up", () => {
		expect(chatMessages(log, []).map((m) => m.seq)).toEqual([1, 2, 4]);
		expect(eventMessage(log[2] as Event)).toBeNull();
		expect(eventMessage(log[1] as Event)?.notice).toBe("wait");
	});
	it("muting someone hides their messages and quick messages", () => {
		expect(chatMessages(log, [1]).map((m) => m.seq)).toEqual([1, 4]);
		expect(chatMessages(log, [0, 1, 2])).toEqual([]);
	});
});

describe("quick message and ping keys", () => {
	const e = (code: string, o: Partial<KeyboardEvent> = {}) => ({
		code,
		ctrlKey: false,
		metaKey: false,
		shiftKey: false,
		altKey: false,
		...o,
	});
	it("Alt+digit and Ctrl+Shift+digit, by physical code", () => {
		expect(communicationKey(e("Digit1", { altKey: true }))).toBe("Alt+1");
		expect(communicationKey(e("Digit3", { ctrlKey: true, shiftKey: true }))).toBe("Ctrl+Mayús+3");
		expect(communicationKey(e("Digit3", { metaKey: true, shiftKey: true }))).toBe("Ctrl+Mayús+3");
	});
	it("other combinations are not communication ones", () => {
		expect(communicationKey(e("Digit1"))).toBeNull();
		expect(communicationKey(e("Digit1", { ctrlKey: true }))).toBeNull();
		expect(communicationKey(e("KeyA", { altKey: true }))).toBeNull();
	});
	it("each quick message and each ping has its shortcut in the table, without repeats", () => {
		const keys = SHORTCUTS.filter((a) => a.context === "table").map((a) => a.keyName);
		for (const a of QUICK_MESSAGES) expect(keys).toContain(a.keyName);
		for (const s of PINGS) expect(keys).toContain(s.keyName);
		expect(new Set(keys).size).toBe(keys.length);
	});
});

describe("friendly phrases", () => {
	it("each one is a different quick message, with text, and reads like the usual ones", () => {
		const kinds = FRIENDLY_MESSAGES.map((a) => a.kind);
		expect(new Set(kinds).size).toBe(kinds.length);
		for (const a of FRIENDLY_MESSAGES) {
			expect(a.text).not.toBe("");
			expect(quickMessageText(a.kind)).toBe(a.text);
			expect(QUICK_MESSAGES.some((x) => x.kind === a.kind)).toBe(false);
		}
	});
});

describe("pings", () => {
	it("the same one again removes it", () => {
		expect(pingAfterChoosing(null, "wait")).toBe("wait");
		expect(pingAfterChoosing("wait", "wait")).toBeNull();
		expect(pingAfterChoosing("wait", "thinking")).toBe("thinking");
	});
});
