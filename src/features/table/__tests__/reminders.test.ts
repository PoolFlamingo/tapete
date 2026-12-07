import { describe, expect, it } from "vitest";
import type { Note } from "@/bindings/Note";
import {
	momentsEntered,
	pendingForPass,
	remindersFor,
	type Snapshot,
	startKey,
	turnStarts,
} from "../reminders";

const base: Snapshot = { turn: 3, active: 0, step: null, phases: false, attacks: 0, since: "300" };
const note = (id: number, reminder: Note["reminder"], author = 0): Note => ({
	id,
	author,
	text: "x",
	temporary: false,
	private: true,
	reminder,
});

describe("when a reminder goes off", () => {
	it("a turn of mine starts once, whoever is looking when it starts", () => {
		const none = new Set<string>();
		expect(turnStarts(base, 0, none)).toBe(true);
		expect(turnStarts({ ...base, active: 1 }, 0, none)).toBe(false);
		expect(turnStarts(base, null, none)).toBe(false);
		expect(turnStarts({ ...base, turn: 0 }, 0, none)).toBe(false);
		const seen = new Set([startKey(base) as string]);
		// Undoing back to the same start, or switching back to that player, does not repeat it.
		expect(turnStarts(base, 0, seen)).toBe(false);
		// Passing again (undo, then pass) is a new start.
		expect(turnStarts({ ...base, since: "301" }, 0, seen)).toBe(true);
	});

	it("the first snapshot and the table before the start fire nothing", () => {
		expect(momentsEntered(null, { ...base, attacks: 1 }, 0)).toEqual([]);
		expect(momentsEntered({ ...base, turn: 0 }, { ...base, turn: 0, attacks: 1 }, 0)).toEqual([]);
		expect(momentsEntered(base, { ...base, attacks: 1 }, null)).toEqual([]);
	});

	it("without phases, an attack of mine is the attack moment", () => {
		expect(momentsEntered(base, { ...base, attacks: 1 }, 0)).toEqual(["attack"]);
		expect(momentsEntered({ ...base, attacks: 2 }, { ...base, attacks: 1 }, 0)).toEqual([]);
	});

	it("with phases, Combat and End are the moments and arrows do not count", () => {
		const p = { ...base, phases: true, step: "main1" as const };
		expect(momentsEntered(p, { ...p, attacks: 1 }, 0)).toEqual([]);
		expect(momentsEntered(p, { ...p, step: "combat" }, 0)).toEqual(["attack"]);
		expect(momentsEntered({ ...p, step: "main2" }, { ...p, step: "end" }, 0)).toEqual(["turnEnd"]);
		expect(momentsEntered({ ...p, step: "combat" }, { ...p, step: "combat" }, 0)).toEqual([]);
	});

	it("a new turn is not an attack or an end, even if the marker went back", () => {
		const p = { ...base, phases: true, step: "beginning" as const };
		expect(momentsEntered({ ...p, turn: 2, active: 1, step: "end" }, p, 0)).toEqual([]);
		expect(momentsEntered({ ...p, since: "1" }, { ...p, step: "combat" }, 0)).toEqual([]);
	});
});

describe("which reminders", () => {
	const notes = [note(1, "turnEnd"), note(2, "attack"), note(3, "turnEnd", 1), note(4, null)];

	it("only mine, of that moment", () => {
		expect(remindersFor(notes, 0, "turnEnd").map((n) => n.id)).toEqual([1]);
		expect(remindersFor(notes, null, "turnEnd")).toEqual([]);
	});

	it("passing the turn is only stopped once per turn", () => {
		expect(pendingForPass(notes, 0, { turn: -1, ids: new Set() }, 3).map((n) => n.id)).toEqual([1]);
		expect(pendingForPass(notes, 0, { turn: 3, ids: new Set([1]) }, 3)).toEqual([]);
		expect(pendingForPass(notes, 0, { turn: 2, ids: new Set([1]) }, 3).map((n) => n.id)).toEqual([
			1,
		]);
	});
});
