import { describe, expect, it } from "vitest";
import { loadDictionary, loadedDictionary } from "../load";
import { interpolate, translate } from "../translate";
import type { Dictionary } from "../types";

const EN: Dictionary = {
	Hello: "Hello",
	"{n} cards": { one: "{n} card", other: "{n} cards" },
	"English only": "English only",
};
const RU: Dictionary = {
	Hello: "Привет",
	"{n} cards": { one: "{n} карта", few: "{n} карты", many: "{n} карт", other: "{n} карты" },
};

describe("translate", () => {
	it("falls back from the language to English and then to the key", () => {
		expect(translate("Hello", "ru", undefined, RU, EN)).toBe("Привет");
		expect(translate("English only", "ru", undefined, RU, EN)).toBe("English only");
		expect(translate("Not translated", "ru", undefined, RU, EN)).toBe("Not translated");
		expect(translate("Hello", "pl", undefined, undefined, EN)).toBe("Hello");
		expect(translate("Hello", "en", undefined, undefined, EN)).toBe("Hello");
	});

	it("elige la forma del plural ruso por n", () => {
		const positions = (n: number) => translate("{n} cards", "ru", { n }, RU, EN);
		expect(positions(1)).toBe("1 карта");
		expect(positions(3)).toBe("3 карты");
		expect(positions(5)).toBe("5 карт");
		expect(positions(21)).toBe("21 карта");
	});

	it("un n que no es número usa other y no rompe", () => {
		expect(translate("{n} cards", "ru", { n: "muchas" }, RU, EN)).toBe("muchas карты");
		expect(translate("{n} cards", "en", undefined, undefined, EN)).toBe("{n} cards");
	});

	it("escribe los números con el formato del idioma", () => {
		// El francés separa los miles con un espacio fino de no separación (U+202F).
		expect(interpolate("{n}", { n: 1234.5 }, "fr-FR")).toBe("1\u202f234,5");
		expect(interpolate("{n}", { n: 1234.5 }, "en-GB")).toBe("1,234.5");
		expect(translate("{n} cards", "en", { n: 1500 }, undefined, EN)).toBe("1,500 cards");
		expect(interpolate("{x} {falta}", { x: "a" }, "es-ES")).toBe("a {falta}");
	});
});

describe("loadDictionary", () => {
	it("has English ready, loads Spanish on demand and survives a missing one", async () => {
		expect(loadedDictionary("en")?.Settings).toBe("Settings");
		const es = await loadDictionary("es");
		expect(es?.Settings).toBe("Ajustes");
		expect(translate("{n} decks", "es", { n: 1 }, es, EN)).toBe("1 deck");
		expect(translate("{n} decks", "es", { n: 3 }, es, EN)).toBe("3 decks");
		const en = loadedDictionary("en") ?? {};
		expect(translate("{n} decks", "en", { n: 1 }, en, en)).toBe("1 deck");
		const ro = await loadDictionary("ro");
		expect(ro === undefined || typeof ro.Settings === "string").toBe(true);
	});
});
