import { describe, expect, it } from "vitest";
import type { DeckKind } from "@/bindings/DeckKind";
import {
	BRACKETS,
	COLORS,
	currencyFormat,
	DECK_KIND_NAMES,
	RARITIES,
	ROLES,
	SUPERTYPES,
	TYPES,
} from "../texts";

/** With normal spaces (Intl puts non-breaking spaces). */
const flat = (s: string) => s.replace(/\s/g, " ");

describe("currencyFormat", () => {
	it("in Spanish: decimal comma, thousands dot and the symbol after", () => {
		const eur = currencyFormat("es", "eur");
		expect(flat(eur.format(12345.5))).toBe("12.345,50 €");
		expect(flat(eur.format(0))).toBe("0,00 €");
		expect(flat(currencyFormat("es", "usd").format(3))).toBe("3,00 US$");
	});

	it("in English: the symbol before", () => {
		expect(currencyFormat("en", "eur").format(1234.5)).toBe("€1,234.50");
		expect(currencyFormat("en", "usd").format(1234.5)).toBe("US$1,234.50");
	});

	it("each language with its format; an unknown one, English", () => {
		expect(flat(currencyFormat("fr", "eur").format(1.5))).toBe("1,50 €");
		expect(flat(currencyFormat("ru", "eur").format(1234.5))).toBe("1 234,50 €");
		expect(currencyFormat("ja", "usd").format(3)).toBe("$3.00");
		expect(currencyFormat("xx", "eur").format(1234.5)).toBe("€1,234.50");
	});

	it("rounds to two decimals", () => {
		expect(currencyFormat("en", "eur").format(0.005)).toBe("€0.01");
		expect(currencyFormat("en", "eur").format(2.344)).toBe("€2.34");
	});
});

/**
 * The keys are set by Rust (`proxy-core::stats`); if one is not here, the screen shows the key in
 * English. These lists copy Rust's.
 */
describe("the tables cover what Rust sends", () => {
	it("roles (stats/roles.rs)", () => {
		expect(Object.keys(ROLES).sort()).toEqual(
			[
				"ramp",
				"draw",
				"removal",
				"wipe",
				"counter",
				"tutor",
				"protection",
				"recursion",
				"tokens",
				"anthem",
				"lifegain",
				"mill",
				"extraTurn",
				"landDenial",
			].sort(),
		);
		for (const [k, f] of Object.entries(ROLES)) {
			expect(f.nombre, k).toBeTruthy();
			expect(f.ayuda, k).toBeTruthy();
		}
	});

	it("types (those of the curve, lands and “Other”)", () => {
		for (const k of [
			"Creature",
			"Planeswalker",
			"Battle",
			"Instant",
			"Sorcery",
			"Artifact",
			"Enchantment",
			"Land",
			"Other",
		])
			expect(TYPES[k]?.nombre, k).toBeTruthy();
		// Each type with its own color in the curve.
		const classNames = Object.values(TYPES).map((x) => x.clase);
		expect(new Set(classNames).size).toBe(classNames.length);
	});

	it("supertypes", () => {
		expect(Object.keys(SUPERTYPES).sort()).toEqual(
			["Legendary", "Basic", "Snow", "World", "Ongoing"].sort(),
		);
	});

	it("mana colors (WUBRG and colorless)", () => {
		expect(Object.keys(COLORS)).toEqual(["W", "U", "B", "R", "G", "C"]);
		for (const [k, c] of Object.entries(COLORS)) {
			expect(c.nombre, k).toBeTruthy();
			expect(c.chip, k).toBeTruthy();
			expect(c.barra, k).toBeTruthy();
		}
	});

	it("Scryfall rarities", () => {
		for (const r of ["common", "uncommon", "rare", "mythic", "special", "bonus"])
			expect(RARITIES[r], r).toBeTruthy();
	});

	it("deck kinds: all of DeckKind", () => {
		const all: DeckKind[] = ["commander", "constructed", "limited"];
		expect(Object.keys(DECK_KIND_NAMES).sort()).toEqual([...all].sort());
	});

	it("brackets: the ones Rust can deduce (2, 3 and 4)", () => {
		expect(Object.keys(BRACKETS).map(Number)).toEqual([2, 3, 4]);
		for (const b of Object.values(BRACKETS)) {
			expect(b.nombre).toBeTruthy();
			expect(b.ayuda).toBeTruthy();
		}
	});
});
