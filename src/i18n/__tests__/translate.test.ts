import { describe, expect, it } from "vitest";
import { loadDictionary, loadedDictionary } from "../load";
import { interpolate, translate } from "../translate";
import type { Dictionary } from "../types";

const EN: Dictionary = {
	Hola: "Hello",
	"{n} cartas": { one: "{n} card", other: "{n} cards" },
	"Solo en inglés": "English only",
};
const RU: Dictionary = {
	Hola: "Привет",
	"{n} cartas": { one: "{n} карта", few: "{n} карты", many: "{n} карт", other: "{n} карты" },
};

describe("traducir", () => {
	it("cae del idioma al inglés y del inglés al español", () => {
		expect(translate("Hola", "ru", undefined, RU, EN)).toBe("Привет");
		expect(translate("Solo en inglés", "ru", undefined, RU, EN)).toBe("English only");
		expect(translate("Sin traducir", "ru", undefined, RU, EN)).toBe("Sin traducir");
		expect(translate("Hola", "pl", undefined, undefined, EN)).toBe("Hello");
		expect(translate("Hola", "es", undefined, undefined, EN)).toBe("Hola");
	});

	it("elige la forma del plural ruso por n", () => {
		const positions = (n: number) => translate("{n} cartas", "ru", { n }, RU, EN);
		expect(positions(1)).toBe("1 карта");
		expect(positions(3)).toBe("3 карты");
		expect(positions(5)).toBe("5 карт");
		expect(positions(21)).toBe("21 карта");
	});

	it("un n que no es número usa other y no rompe", () => {
		expect(translate("{n} cartas", "ru", { n: "muchas" }, RU, EN)).toBe("muchas карты");
		expect(translate("{n} cartas", "en", undefined, undefined, EN)).toBe("{n} cards");
	});

	it("escribe los números con el formato del idioma", () => {
		// El francés separa los miles con un espacio fino de no separación (U+202F).
		expect(interpolate("{n}", { n: 1234.5 }, "fr-FR")).toBe("1\u202f234,5");
		expect(interpolate("{n}", { n: 1234.5 }, "en-GB")).toBe("1,234.5");
		expect(translate("{n} cartas", "en", { n: 1500 }, undefined, EN)).toBe("1,500 cards");
		expect(interpolate("{x} {falta}", { x: "a" }, "es-ES")).toBe("a {falta}");
	});
});

describe("cargarDiccionario", () => {
	it("el inglés ya está, el español solo trae plurales y uno sin diccionario no rompe", async () => {
		expect(loadedDictionary("en")?.Ajustes).toBe("Settings");
		const es = await loadDictionary("es");
		expect(es?.Ajustes).toBeUndefined();
		expect(translate("{n} decks", "es", { n: 1 }, es, EN)).toBe("1 deck");
		expect(translate("{n} decks", "es", { n: 3 }, es, EN)).toBe("3 decks");
		const en = loadedDictionary("en") ?? {};
		expect(translate("{n} decks", "en", { n: 1 }, en, en)).toBe("1 deck");
		// Mientras no haya diccionario de rumano, se queda sin él (cae al inglés).
		const ro = await loadDictionary("ro");
		expect(ro === undefined || typeof ro.Ajustes === "string").toBe(true);
	});
});
