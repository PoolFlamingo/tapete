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
		expect(hasCriteria({ ...F, texto: "   " })).toBe(false);
		expect(hasCriteria({ ...F, set: " " })).toBe(false);
	});

	it("a text or any filter counts, but not the order", () => {
		expect(hasCriteria({ ...F, texto: "bolt" })).toBe(true);
		expect(hasCriteria({ ...F, colores: ["r"] })).toBe(true);
		expect(hasCriteria({ ...F, coste: { comparador: "igual", valor: 0 } })).toBe(true);
		expect(hasCriteria({ ...F, orden: "eur", descendente: true })).toBe(false);
	});

	it("counts each filter once", () => {
		expect(countFilters({ ...F, colores: ["r", "g"], rarezas: ["rare"], formato: "modern" })).toBe(
			3,
		);
	});
});

describe("filtersKey", () => {
	it("typing does not change the key; a filter or the order does", () => {
		const base = filtersKey(F);
		expect(filtersKey({ ...F, texto: "bolt", exacto: true })).toBe(base);
		expect(filtersKey({ ...F, tipo: "land" })).not.toBe(base);
		expect(filtersKey({ ...F, orden: "fecha" })).not.toBe(base);
	});
});

describe("splitSymbols", () => {
	it("separates letters from symbols", () => {
		expect(splitSymbols("{T}: Add {W/U}.")).toEqual([
			{ simbolo: true, texto: "T" },
			{ simbolo: false, texto: ": Add " },
			{ simbolo: true, texto: "W/U" },
			{ simbolo: false, texto: "." },
		]);
	});

	it("a text without symbols, or empty", () => {
		expect(splitSymbols("Vuela")).toEqual([{ simbolo: false, texto: "Vuela" }]);
		expect(splitSymbols("")).toEqual([]);
	});
});
