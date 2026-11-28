import { describe, expect, it } from "vitest";
import {
	countFilters,
	DEFAULT_FILTERS as F,
	filtersKey,
	hasCriteria,
	splitSymbols,
} from "../query";

describe("hasCriteria and countFilters", () => {
	it("with no text or filters there is nothing to search for", () => {
		expect(hasCriteria(F)).toBe(false);
		expect(hasCriteria({ ...F, text: "   " })).toBe(false);
		expect(hasCriteria({ ...F, set: " " })).toBe(false);
	});

	it("a text or any filter counts, but not the order", () => {
		expect(hasCriteria({ ...F, text: "bolt" })).toBe(true);
		expect(hasCriteria({ ...F, colors: ["r"] })).toBe(true);
		expect(hasCriteria({ ...F, cost: { comparator: "equal", value: 0 } })).toBe(true);
		expect(hasCriteria({ ...F, order: "eur", descending: true })).toBe(false);
	});

	it("counts each filter once", () => {
		expect(countFilters({ ...F, colors: ["r", "g"], rarities: ["rare"], format: "modern" })).toBe(
			3,
		);
	});
});

describe("filtersKey", () => {
	it("typing does not change the key; a filter or the order does", () => {
		const base = filtersKey(F);
		expect(filtersKey({ ...F, text: "bolt", exact: true })).toBe(base);
		expect(filtersKey({ ...F, kind: "land" })).not.toBe(base);
		expect(filtersKey({ ...F, order: "date" })).not.toBe(base);
	});
});

describe("splitSymbols", () => {
	it("separates letters from symbols", () => {
		expect(splitSymbols("{T}: Add {W/U}.")).toEqual([
			{ symbol: true, text: "T" },
			{ symbol: false, text: ": Add " },
			{ symbol: true, text: "W/U" },
			{ symbol: false, text: "." },
		]);
	});

	it("a text without symbols, or empty", () => {
		expect(splitSymbols("Vuela")).toEqual([{ symbol: false, text: "Vuela" }]);
		expect(splitSymbols("")).toEqual([]);
	});
});
