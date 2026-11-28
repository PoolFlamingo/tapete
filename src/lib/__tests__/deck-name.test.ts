import { readFileSync } from "node:fs";
import { describe, expect, it } from "vitest";
import { UNTITLED_NAMES, visibleName } from "../deck-name";

const LANGUAGES = [
	"es",
	"en",
	"fr",
	"de",
	"it",
	"pt",
	"ro",
	"pl",
	"nl",
	"ru",
	"uk",
	"ja",
	"ko",
	"zhs",
	"zht",
];

describe("visibleName", () => {
	it("has the «Untitled deck» of every dictionary", () => {
		for (const l of LANGUAGES) {
			const dict = JSON.parse(
				readFileSync(new URL(`../../i18n/${l}/shell.json`, import.meta.url), "utf8"),
			) as Record<string, string>;
			expect(UNTITLED_NAMES.has(dict["Untitled deck"]), l).toBe(true);
		}
	});

	it("translates the factory name and leaves the others", () => {
		expect(visibleName("Untitled deck", "Deck sin título")).toBe("Deck sin título");
		expect(visibleName("無題のデッキ", "Untitled deck")).toBe("Untitled deck");
		expect(visibleName("Mi deck", "Deck sin título")).toBe("Mi deck");
		expect(visibleName("Untitled deck 2", "Deck sin título")).toBe("Untitled deck 2");
	});
});
