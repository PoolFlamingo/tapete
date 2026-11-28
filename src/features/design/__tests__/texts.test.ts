import { describe, expect, it } from "vitest";
import type { DesignWarning } from "@/bindings/DesignWarning";
import { CARD_LAYOUTS, isSevere, warningLevel, warningText } from "../texts";

/** A fake `t()`: no translation, it only fills in the variables (and marks the missing ones). */
const t = (es: string, p?: Record<string, string | number>) =>
	es.replace(/\{(\w+)\}/g, (_, k) => (p?.[k] != null ? String(p[k]) : `FALTA:${k}`));

/** One of each kind: if Rust adds another, the `switch` stops compiling. */
const ALL: DesignWarning[] = [
	{ kind: "sinTextoOficial" },
	{ kind: "textoNoCabe", hueco: "reglas", sobra: 2.345 },
	{ kind: "tituloReducido", hueco: "titulo" },
	{ kind: "reglasEditadas", cara: 0, lang: "es" },
	{ kind: "faltaNombre", cara: 1, lang: "en" },
	{ kind: "letraNoEncontrada", familia: "Beleren" },
	{ kind: "faltanSimbolos", simbolos: ["{W/P}", "{H}"] },
	{ kind: "packSinLayout", layout: "saga" },
	{ kind: "layoutDesconocido", layout: "reversible_card" },
	{ kind: "coleccionPerdida" },
	{ kind: "sinCinta" },
	{ kind: "faltanLetras", lang: "ja" },
];

describe("warningText", () => {
	it("every kind of issue has its text, with no unfilled variables", () => {
		for (const a of ALL) {
			const s = warningText(a, t);
			expect(s, a.kind).toBeTruthy();
			expect(s, a.kind).not.toContain("FALTA:");
		}
	});

	it("textoNoCabe: the millimeters over, rounded to one decimal", () => {
		expect(warningText({ kind: "textoNoCabe", hueco: "reglas", sobra: 2.345 }, t)).toContain(
			"2.3 mm too long",
		);
		expect(warningText({ kind: "textoNoCabe", hueco: "reglas", sobra: 0 }, t)).toContain(
			"0 mm too long",
		);
	});

	it("tituloReducido: tells the type line apart from the title", () => {
		expect(warningText({ kind: "tituloReducido", hueco: "tipo" }, t)).toMatch(/^The type line/);
		expect(warningText({ kind: "tituloReducido", hueco: "titulo" }, t)).toMatch(/^The title/);
		// Any other slot counts as a title.
		expect(warningText({ kind: "tituloReducido", hueco: "otro" }, t)).toMatch(/^The title/);
	});

	it("reglasEditadas, faltaNombre and faltanLetras: the language by its own name", () => {
		expect(warningText({ kind: "reglasEditadas", cara: 0, lang: "es" }, t)).toBe(
			"Rules written by hand (Español).",
		);
		expect(warningText({ kind: "faltaNombre", cara: 0, lang: "ja" }, t)).toBe(
			"Missing themed name (日本語): the original is used.",
		);
		expect(warningText({ kind: "faltanLetras", lang: "zht" }, t)).toContain("繁體中文");
		expect(isSevere({ kind: "faltanLetras", lang: "ko" })).toBe(true);
	});

	it("letraNoEncontrada, packSinLayout and layoutDesconocido name what is missing", () => {
		expect(warningText({ kind: "letraNoEncontrada", familia: "Beleren" }, t)).toContain(
			"“Beleren”",
		);
		expect(warningText({ kind: "packSinLayout", layout: "saga" }, t)).toContain("“saga”");
		expect(warningText({ kind: "layoutDesconocido", layout: "raro" }, t)).toContain("(raro)");
	});

	it("faltanSimbolos: the comma-separated list", () => {
		expect(warningText({ kind: "faltanSimbolos", simbolos: ["{W/P}", "{H}"] }, t)).toContain(
			"({W/P}, {H})",
		);
		expect(warningText({ kind: "faltanSimbolos", simbolos: ["{C}"] }, t)).toContain("({C})");
	});

	it("fixed texts come out as they are", () => {
		expect(warningText({ kind: "sinTextoOficial" }, t)).toMatch(
			/^This card has no printing in the design language/,
		);
		expect(warningText({ kind: "coleccionPerdida" }, t)).toBe(
			"This card's collection no longer exists: the defaults are used.",
		);
	});
});

describe("isSevere", () => {
	it("only text that does not fit and missing symbols or fonts are severe", () => {
		const severe = ALL.filter(isSevere).map((a) => a.kind);
		expect(severe).toEqual(["textoNoCabe", "faltanSimbolos", "faltanLetras"]);
	});
});

describe("warningLevel", () => {
	it("severe ones are errors, degraded output is a warning and the rest is information", () => {
		const level = (n: string) => ALL.filter((a) => warningLevel(a) === n).map((a) => a.kind);
		expect(level("error")).toEqual(["textoNoCabe", "faltanSimbolos", "faltanLetras"]);
		expect(level("info")).toEqual(["sinTextoOficial", "reglasEditadas"]);
		expect(level("aviso")).toHaveLength(ALL.length - 5);
	});
});

describe("CARD_LAYOUTS", () => {
	it("all have a name and none is repeated", () => {
		const names = Object.values(CARD_LAYOUTS);
		expect(names.every((n) => n.length > 0)).toBe(true);
		expect(new Set(names).size).toBe(names.length);
	});
});
