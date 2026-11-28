import { describe, expect, it } from "vitest";
import type { Action } from "@/bindings/Action";
import type { Event } from "@/bindings/Event";
import type { Note } from "@/bindings/Note";
import { eventText } from "../event-texts";
import { visibleInLog } from "../log-logic";
import { splitNotes } from "../note-logic";

const t = (source: string, vars?: Record<string, string | number>) =>
	source.replace(/\{(\w+)\}/g, (_, k: string) => String(vars?.[k] ?? `{${k}}`));

const note = (id: number, author: number, extra: Partial<Note> = {}): Note => ({
	id,
	author: author,
	text: `n${id}`,
	temporary: false,
	private: false,
	...extra,
});

const enlargeEvent = (action: Action): Event => ({
	seq: 1,
	tMs: 0,
	actor: { type: "player", id: 0 },
	change: { type: "action", action: action },
});

describe("splitNotes", () => {
	it("separates mine from the others', by seat and by creation order", () => {
		const notes = [note(4, 2), note(1, 0), note(3, 1), note(2, 0), note(5, 1)];
		const r = splitNotes(notes, 0, [0, 1, 2]);
		expect(r.mine.map((n) => n.id)).toEqual([1, 2]);
		expect(r.foreignOnes.map((a) => [a.author, a.notes.map((n) => n.id)])).toEqual([
			[1, [3, 5]],
			[2, [4]],
		]);
	});

	it("a spectator has no notes of their own and seats without notes do not show up", () => {
		const r = splitNotes([note(1, 1)], null, [0, 1, 2]);
		expect(r.mine).toEqual([]);
		expect(r.foreignOnes.map((a) => a.author)).toEqual([1]);
	});
});

describe("notes in the log", () => {
	it("a private one does not show up, nor is it named when deleted", () => {
		const isPrivate = {
			type: "addNote",
			text: "secreto",
			temporary: false,
			private: true,
		} as const;
		expect(visibleInLog(enlargeEvent(isPrivate))).toBe(false);
		expect(
			visibleInLog(
				enlargeEvent({ type: "editNote", id: 1, text: "x", temporary: false, private: true }),
			),
		).toBe(false);
		expect(visibleInLog(enlargeEvent({ type: "removeNote", id: 1 }))).toBe(false);
	});

	it("a public one shows up with its text", () => {
		const e = enlargeEvent({
			type: "addNote",
			text: "3 de maná",
			temporary: true,
			private: false,
		});
		expect(visibleInLog(e)).toBe(true);
		expect(eventText(e, { cards: {}, players: {} }, t)).toBe("? adds a note: “3 de maná”");
	});

	it("what is not a note still shows up", () => {
		expect(visibleInLog(enlargeEvent({ type: "shuffle" }))).toBe(true);
	});
});
