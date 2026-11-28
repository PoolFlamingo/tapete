import { describe, expect, it } from "vitest";
import { checkLanguage } from "../check-translations.mjs";

const requested = new Map([
	["Hola", "a.tsx"],
	["{n} cartas", "a.tsx"],
	["Deck de {nombre}", "a.tsx"],
]);
const base = { areasEn: ["common"], requested, en: {} };

describe("checkLanguage", () => {
	it("a complete dictionary passes", () => {
		const r = checkLanguage({
			...base,
			code: "pl",
			locale: "pl-PL",
			areas: {
				common: {
					Hola: "Cześć",
					"{n} cartas": {
						one: "{n} karta",
						few: "{n} karty",
						many: "{n} kart",
						other: "{n} karty",
					},
					"Deck de {nombre}": "Talia {nombre}",
				},
			},
		});
		expect(r.errors).toEqual([]);
	});

	it("reports what is missing, the changed placeholder and the missing plural form", () => {
		const r = checkLanguage({
			...base,
			code: "pl",
			locale: "pl-PL",
			areas: {
				common: {
					"{n} cartas": { one: "{n} karta", many: "{n} kart", other: "{n} karty" },
					"Deck de {nombre}": "Talia {m}",
				},
			},
		});
		expect(r.errors).toHaveLength(3);
		expect(r.errors.some((e) => e.startsWith('missing "Hola"'))).toBe(true);
		expect(r.errors.some((e) => e.includes("different placeholders") && e.includes("{m}"))).toBe(
			true,
		);
		expect(r.errors.some((e) => e.includes("is missing «few»"))).toBe(true);
	});

	it("rejects a plural without {n} and categories the language does not have", () => {
		const r = checkLanguage({
			...base,
			code: "ja",
			locale: "ja-JP",
			areas: {
				common: {
					Hola: { other: "こんにちは" },
					"{n} cartas": { one: "{n} 枚", other: "{n} 枚" },
					"Deck de {nombre}": "{nombre} のデッキ",
				},
			},
		});
		expect(r.errors).toHaveLength(2);
	});

	it("warns about unused entries and entries identical to English, without failing", () => {
		const r = checkLanguage({
			...base,
			code: "fr",
			locale: "fr-FR",
			en: { Hola: "Hello" },
			areas: {
				common: {
					Hola: "Hello",
					"{n} cartas": { one: "{n} carte", many: "{n} de cartes", other: "{n} cartes" },
					"Deck de {nombre}": "Deck de {nombre}",
					Viejo: "Vieux",
				},
			},
		});
		expect(r.errors).toEqual([]);
		expect(r.warnings).toHaveLength(2);
	});

	it("reports an area that English has and the language does not", () => {
		const r = checkLanguage({
			...base,
			code: "fr",
			locale: "fr-FR",
			requested: new Map(),
			areas: { otra: {} },
		});
		expect(r.errors).toEqual(["missing area common.json"]);
	});

	it("counts strings duplicated within one file as errors", () => {
		const r = checkLanguage({
			...base,
			code: "fr",
			locale: "fr-FR",
			duplicates: ['duplicated in common: "Hola"'],
			areas: {
				common: {
					Hola: "Salut",
					"{n} cartas": { one: "{n} carte", many: "{n} de cartes", other: "{n} cartes" },
					"Deck de {nombre}": "Deck de {nombre}",
				},
			},
		});
		expect(r.errors).toEqual(['duplicated in common: "Hola"']);
	});
});

describe("checkLanguage (English, the source)", () => {
	const source = {
		...base,
		code: "en",
		locale: "en-GB",
		requested: new Map([
			["Hello", "a.tsx"],
			["{n} cards", "a.tsx"],
		]),
	};

	it("passes when each value is the source string, or a plural whose `other` is", () => {
		const r = checkLanguage({
			...source,
			areas: {
				common: { Hello: "Hello", "{n} cards": { one: "{n} card", other: "{n} cards" } },
			},
		});
		expect(r.errors).toEqual([]);
	});

	it("fails on a different value, a missing string and a missing area", () => {
		const r = checkLanguage({
			...source,
			areas: { otra: { Hello: "Hi" } },
			requested: new Map([["Bye", "a.tsx"]]),
		});
		expect(r.errors).toHaveLength(3);
		expect(r.errors).toContain('in en the value must be the source: "Hello"');
		expect(r.errors.some((e) => e.includes('"Bye"'))).toBe(true);
		expect(r.errors.some((e) => e.includes("common.json"))).toBe(true);
	});

	it("fails on a plural whose `other` is not the source", () => {
		const r = checkLanguage({
			...source,
			areas: {
				common: { Hello: "Hello", "{n} cards": { one: "{n} card", other: "{n} items" } },
			},
		});
		expect(r.errors).toEqual(['in en the value must be the source: "{n} cards"']);
	});

	it("does not ask other languages to repeat the source", () => {
		const r = checkLanguage({
			...source,
			code: "de",
			locale: "de-DE",
			areas: {
				common: { Hello: "Hallo", "{n} cards": { one: "{n} Karte", other: "{n} Karten" } },
			},
		});
		expect(r.errors).toEqual([]);
	});
});
