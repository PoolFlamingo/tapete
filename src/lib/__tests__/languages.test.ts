import { describe, expect, it } from "vitest";
import {
	isLang,
	LANGS,
	LANGUAGES,
	languageInfo,
	localeOf,
	SCRYFALL_LANGUAGES,
} from "@/lib/languages";

describe("tabla de idiomas", () => {
	it("tiene los 15, sin repetir, en el orden de LANGS", () => {
		expect(LANGUAGES).toHaveLength(15);
		expect(new Set(LANGUAGES.map((i) => i.codigo)).size).toBe(15);
		expect(LANGUAGES.map((i) => i.codigo)).toEqual([...LANGS]);
	});

	it("cada locale es un BCP-47 canónico", () => {
		for (const i of LANGUAGES) expect(Intl.getCanonicalLocales(i.locale)).toEqual([i.locale]);
	});

	it("los de Scryfall son los 11 con cartas impresas", () => {
		expect(SCRYFALL_LANGUAGES.map((i) => i.codigo)).toEqual([
			"en",
			"es",
			"fr",
			"de",
			"it",
			"pt",
			"ja",
			"ko",
			"ru",
			"zhs",
			"zht",
		]);
		expect(LANGUAGES.filter((i) => i.impresas)).toHaveLength(11);
	});

	it("reconoce los códigos y cae al inglés con uno desconocido", () => {
		expect(isLang("zhs")).toBe(true);
		expect(isLang("ph")).toBe(false);
		expect(isLang(3)).toBe(false);
		expect(languageInfo("xx").codigo).toBe("en");
		expect(localeOf("pt")).toBe("pt-BR");
	});
});
