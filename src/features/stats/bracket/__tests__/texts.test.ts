import { describe, expect, it } from "vitest";
import type { Bracket } from "@/bindings/Bracket";
import type { BracketCombo } from "@/bindings/BracketCombo";
import type { BracketReport } from "@/bindings/BracketReport";
import type { Vars } from "@/i18n/translate";
import { bracketName, tableText, turnText } from "../texts";

/** The source string with its data, without plurals. */
const t = (s: string, vars: Vars = {}) =>
	s.replace(/\{(\w+)\}/g, (_, k: string) => String(vars[k])).replace(/##.*/, "");

const card = (name: string) => ({ name, count: 1, ids: [name] });

function combo(names: string[], over: Partial<BracketCombo> = {}): BracketCombo {
	return {
		id: names.join("-"),
		cards: names.map(card),
		outcome: "win",
		weight: "counts",
		dismissed: false,
		needs: [],
		mana: 0,
		conditional: false,
		results: [],
		landDenial: false,
		...over,
	};
}

function bracket(over: Partial<Bracket> = {}): Bracket {
	return {
		level: 4,
		reasons: [],
		cuts: [],
		gameChangers: [card("A"), card("B"), card("C")],
		fastMana: [],
		extraTurns: [],
		massLandDenial: [],
		combos: [],
		combosState: "fresh",
		combosAsOf: null,
		combosPending: false,
		levelWithDoubtful: 4,
		...over,
	};
}

const report = {
	playsLike: 3,
	clock: { firstOut: 7, tableOut: null },
} as BracketReport;

describe("what is told to the table", () => {
	it("the bracket, how it plays, the combos and the turns", () => {
		const b = bracket({ combos: [combo(["Bloom Tender", "High Alert"])] });
		expect(tableText(t, b, report)).toBe(
			"Bracket 4 · High-Power · plays like a 3 · 3 Game Changers · " +
				"Two-card combos: Bloom Tender + High Alert · " +
				"first opponent out: Turn 7, whole table: After turn 15 (nobody in the way)",
		);
		// While it is being worked out, only what the rules say.
		expect(tableText(t, b, null)).toBe(
			"Bracket 4 · High-Power · 3 Game Changers · Two-card combos: Bloom Tender + High Alert",
		);
	});

	it("never says there are no combos without having looked", () => {
		expect(tableText(t, bracket(), null)).toContain("no two-card combos");
		expect(tableText(t, bracket({ combosState: "unchecked" }), null)).toContain(
			"combos not checked",
		);
	});

	it("only the ones that count, three at most", () => {
		const b = bracket({
			combos: [
				combo(["A", "B"]),
				combo(["C", "D"], { dismissed: true }),
				combo(["E", "F"], { weight: "doubtful" }),
				...["G", "H", "I"].map((x) => combo([x, "J"])),
			],
		});
		expect(tableText(t, b, null)).toContain("Two-card combos: A + B, G + J, H + J, …");
	});

	it("those that are not intended are told too", () => {
		const b = bracket({ level: 3, combos: [combo(["C", "D"], { dismissed: true })] });
		const text = tableText(t, b, null);
		expect(text).toContain("has these two-card combos, not intended: C + D");
		expect(text).not.toContain("no two-card combos");
	});
});

it("names and turns", () => {
	expect([1, 2, 5].map(bracketName)).toEqual([
		"1 · Exhibition",
		"2 · Battlecruiser",
		"5 · Unlimited",
	]);
	expect([turnText(t, 4), turnText(t, null)]).toEqual(["Turn 4", "After turn 15"]);
});
