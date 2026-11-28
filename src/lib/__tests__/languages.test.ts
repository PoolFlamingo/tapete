import { describe, expect, it } from "vitest";
import {
	isLang,
	LANGS,
	LANGUAGES,
	languageInfo,
	localeOf,
	SCRYFALL_LANGUAGES,
} from "@/lib/languages";

describe("language table", () => {
	it("has all 15, without repeats, in the order of LANGS", () => {
		expect(LANGUAGES).toHaveLength(15);
		expect(new Set(LANGUAGES.map((i) => i.codigo)).size).toBe(15);
		expect(LANGUAGES.map((i) => i.codigo)).toEqual([...LANGS]);
	});

	it("each locale is a canonical BCP-47", () => {
		for (const i of LANGUAGES) expect(Intl.getCanonicalLocales(i.locale)).toEqual([i.locale]);
	});

	it("the Scryfall ones are the 11 with printed cards", () => {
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

	it("recognises the codes and falls back to English with an unknown one", () => {
		expect(isLang("zhs")).toBe(true);
		expect(isLang("ph")).toBe(false);
		expect(isLang(3)).toBe(false);
		expect(languageInfo("xx").codigo).toBe("en");
		expect(localeOf("pt")).toBe("pt-BR");
	});
});
