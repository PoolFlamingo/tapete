import { describe, expect, it } from "vitest";
import { groupedNames, playedCount } from "../unidentified";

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
});
