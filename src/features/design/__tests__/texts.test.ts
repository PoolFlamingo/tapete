import { describe, expect, it } from "vitest";
import type { DesignWarning } from "@/bindings/DesignWarning";
import { CARD_LAYOUTS, isSevere, warningLevel, warningText } from "../texts";

/** Un `t()` de mentira: sin traducir, solo rellena las variables (y marca las que falten). */
const t = (es: string, p?: Record<string, string | number>) =>
	es.replace(/\{(\w+)\}/g, (_, k) => (p?.[k] != null ? String(p[k]) : `FALTA:${k}`));

/** Uno de cada tipo: si Rust añade otro, el `switch` deja de compilar. */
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

describe("textoAviso", () => {
	it("cada tipo de aviso tiene su texto, sin variables sin rellenar", () => {
		for (const a of ALL) {
			const s = warningText(a, t);
			expect(s, a.kind).toBeTruthy();
			expect(s, a.kind).not.toContain("FALTA:");
		}
	});

	it("textoNoCabe: los milímetros que sobran, redondeados a un decimal", () => {
		expect(warningText({ kind: "textoNoCabe", hueco: "reglas", sobra: 2.345 }, t)).toContain(
			"sobran 2.3 mm",
		);
		expect(warningText({ kind: "textoNoCabe", hueco: "reglas", sobra: 0 }, t)).toContain(
			"sobran 0 mm",
		);
	});

	it("tituloReducido: distingue la línea de tipo del título", () => {
		expect(warningText({ kind: "tituloReducido", hueco: "tipo" }, t)).toMatch(/^La línea de tipo/);
		expect(warningText({ kind: "tituloReducido", hueco: "titulo" }, t)).toMatch(/^El título/);
		// Cualquier otro hueco cuenta como título.
		expect(warningText({ kind: "tituloReducido", hueco: "otro" }, t)).toMatch(/^El título/);
	});

	it("reglasEditadas, faltaNombre y faltanLetras: el idioma por su nombre propio", () => {
		expect(warningText({ kind: "reglasEditadas", cara: 0, lang: "es" }, t)).toBe(
			"Reglas escritas a mano (Español).",
		);
		expect(warningText({ kind: "faltaNombre", cara: 0, lang: "ja" }, t)).toBe(
			"Falta el nombre temático (日本語): se usa el original.",
		);
		expect(warningText({ kind: "faltanLetras", lang: "zht" }, t)).toContain("繁體中文");
		expect(isSevere({ kind: "faltanLetras", lang: "ko" })).toBe(true);
	});

	it("letraNoEncontrada, packSinLayout y layoutDesconocido nombran lo que falta", () => {
		expect(warningText({ kind: "letraNoEncontrada", familia: "Beleren" }, t)).toContain(
			"«Beleren»",
		);
		expect(warningText({ kind: "packSinLayout", layout: "saga" }, t)).toContain("«saga»");
		expect(warningText({ kind: "layoutDesconocido", layout: "raro" }, t)).toContain("(raro)");
	});

	it("faltanSimbolos: la lista separada por comas", () => {
		expect(warningText({ kind: "faltanSimbolos", simbolos: ["{W/P}", "{H}"] }, t)).toContain(
			"({W/P}, {H})",
		);
		expect(warningText({ kind: "faltanSimbolos", simbolos: ["{C}"] }, t)).toContain("({C})");
	});

	it("los textos fijos salen tal cual", () => {
		expect(warningText({ kind: "sinTextoOficial" }, t)).toMatch(
			/^No hay impresión de esta carta en el idioma de diseño/,
		);
		expect(warningText({ kind: "coleccionPerdida" }, t)).toBe(
			"La colección de esta carta ya no existe: se usan los valores de fábrica.",
		);
	});
});

describe("esGrave", () => {
	it("solo el texto que no cabe y los símbolos o letras que faltan son graves", () => {
		const severe = ALL.filter(isSevere).map((a) => a.kind);
		expect(severe).toEqual(["textoNoCabe", "faltanSimbolos", "faltanLetras"]);
	});
});

describe("nivelAviso", () => {
	it("los graves son errores, lo que se degrada es aviso y lo demás es información", () => {
		const level = (n: string) => ALL.filter((a) => warningLevel(a) === n).map((a) => a.kind);
		expect(level("error")).toEqual(["textoNoCabe", "faltanSimbolos", "faltanLetras"]);
		expect(level("info")).toEqual(["sinTextoOficial", "reglasEditadas"]);
		expect(level("aviso")).toHaveLength(ALL.length - 5);
	});
});

describe("MAQUETACIONES", () => {
	it("todas tienen nombre y no se repite ninguno", () => {
		const names = Object.values(CARD_LAYOUTS);
		expect(names.every((n) => n.length > 0)).toBe(true);
		expect(new Set(names).size).toBe(names.length);
	});
});
