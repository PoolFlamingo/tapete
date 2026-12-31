import { describe, expect, it } from "vitest";
import type { Event } from "@/bindings/Event";
import { undoableLines } from "../undo-logic";

const play = (seq: number, actor: number, type = "life") =>
	({
		seq,
		actor: { type: "player", id: actor },
		change: { type: "action", action: { type } },
	}) as unknown as Event;
const restore = (seq: number, undone: number | null) =>
	({
		seq,
		actor: { type: "player", id: 0 },
		change: { type: "restore", undone },
	}) as unknown as Event;

describe("undoableLines", () => {
	it("offers every play on this device, never the chat or the notes", () => {
		const log = [play(1, 0), play(2, 1), play(3, 0, "chat"), play(4, 0, "addNote"), play(5, 0)];
		expect([...undoableLines(log, 0, false)]).toEqual([5, 2, 1]);
	});

	it("online, only mine since the last play of somebody else", () => {
		const log = [play(1, 0), play(2, 1), play(3, 0), play(4, 1, "chat"), play(5, 0)];
		expect([...undoableLines(log, 0, true)]).toEqual([5, 3]);
		expect(undoableLines(log, 1, true).size).toBe(0);
	});

	it("does not go past the start of another game", () => {
		const log = [play(1, 0), restore(2, null), play(3, 0), restore(5, 4)];
		expect([...undoableLines(log, 0, false)]).toEqual([3]);
	});
});
