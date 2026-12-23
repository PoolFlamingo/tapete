import { describe, expect, it } from "vitest";
import { groupedNames, hasExperimental, playedCount } from "../unidentified";

describe("unidentified cards", () => {
	it("the names are grouped by copies and cut", () => {
		expect(groupedNames(["Marea", "Reina", "Marea"])).toBe("Marea ×2, Reina");
		expect(groupedNames(["a", "b", "c", "d", "e", "f", "g", "h", "h"])).toBe(
			"a, b, c, d, e, f (+2)",
		);
		expect(groupedNames([])).toBe("");
	});
	it("they only count if the game plays them", () => {
		const l = { counted: 98, experimental: ["x"], missing: ["a", "b", "c"] };
		expect(playedCount(l, false)).toBe(98);
		expect(playedCount(l, true)).toBe(102);
		expect(playedCount(null, true)).toBe(0);
	});
	it("a list asks for them only if it names one", () => {
		const list = (id: string, commanders: string[], cards: string[]) => ({
			id,
			name: id,
			commanders,
			cards,
		});
		const l = {
			lists: [
				list("led", ["hanno"], ["a"]),
				list("has", ["a"], ["bala"]),
				list("no", ["a"], ["b"]),
			],
			experimental: ["Hanno", "Bala"],
			experimentalIds: ["hanno", "bala"],
		};
		expect(hasExperimental(l, "led")).toBe(true);
		expect(hasExperimental(l, "has")).toBe(true);
		expect(hasExperimental(l, "no")).toBe(false);
		// The whole deck.
		expect(hasExperimental(l, null)).toBe(true);
		expect(hasExperimental({ ...l, experimental: [] }, null)).toBe(false);
		expect(hasExperimental(null, "led")).toBe(false);
	});
});
