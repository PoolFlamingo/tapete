import { describe, expect, it } from "vitest";
import {
	countFilters,
	DEFAULT_FILTERS as F,
	filtersKey,
	hasCriteria,
	splitSymbols,
} from "../query";

describe("hayCriterio y cuantosFiltros", () => {
	it("sin texto ni filtros no hay nada que buscar", () => {
		expect(hasCriteria(F)).toBe(false);
		expect(hasCriteria({ ...F, texto: "   " })).toBe(false);
		expect(hasCriteria({ ...F, set: " " })).toBe(false);
	});

	it("vale un texto o cualquier filtro, pero no el orden", () => {
		expect(hasCriteria({ ...F, texto: "bolt" })).toBe(true);
		expect(hasCriteria({ ...F, colores: ["r"] })).toBe(true);
		expect(hasCriteria({ ...F, coste: { comparador: "igual", valor: 0 } })).toBe(true);
		expect(hasCriteria({ ...F, orden: "eur", descendente: true })).toBe(false);
	});

	it("cuenta cada filtro una vez", () => {
		expect(countFilters({ ...F, colores: ["r", "g"], rarezas: ["rare"], formato: "modern" })).toBe(
			3,
		);
	});
});

describe("claveDeFiltros", () => {
	it("escribir no cambia la clave; un filtro o el orden, sí", () => {
		const base = filtersKey(F);
		expect(filtersKey({ ...F, texto: "bolt", exacto: true })).toBe(base);
		expect(filtersKey({ ...F, tipo: "land" })).not.toBe(base);
		expect(filtersKey({ ...F, orden: "fecha" })).not.toBe(base);
	});
});

describe("partirSimbolos", () => {
	it("separa las letras de los símbolos", () => {
		expect(splitSymbols("{T}: Add {W/U}.")).toEqual([
			{ simbolo: true, texto: "T" },
			{ simbolo: false, texto: ": Add " },
			{ simbolo: true, texto: "W/U" },
			{ simbolo: false, texto: "." },
		]);
	});

	it("un texto sin símbolos o vacío", () => {
		expect(splitSymbols("Vuela")).toEqual([{ simbolo: false, texto: "Vuela" }]);
		expect(splitSymbols("")).toEqual([]);
	});
});
