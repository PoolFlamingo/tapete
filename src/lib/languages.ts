/**
 * The app's languages: those of the interface and of the designed cards are the same, with
 * Scryfall's codes (`pt`, `zhs`, `zht`) so that the screen language, the design language and
 * a deck's use the same key. Each one's BCP-47 goes in `locale` (for `Intl` and
 * `<html lang>`).
 *
 * Each language's name is in its own language and is not translated: that way it is
 * recognised in a selector.
 */

export const LANGS = [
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
] as const;

export type Lang = (typeof LANGS)[number];

export type Language = {
	code: Lang;
	/** The name in its language. */
	native: string;
	/** ISO code of its flag's country. */
	country: string;
	/** BCP-47, for `Intl` and `<html lang>`. */
	locale: string;
	/** Whether Scryfall has cards printed in this language. */
	printed: boolean;
};

export const LANGUAGES: readonly Language[] = [
	{ code: "es", native: "Español", country: "ES", locale: "es-ES", printed: true },
	{ code: "en", native: "English", country: "GB", locale: "en-GB", printed: true },
	{ code: "fr", native: "Français", country: "FR", locale: "fr-FR", printed: true },
	{ code: "de", native: "Deutsch", country: "DE", locale: "de-DE", printed: true },
	{ code: "it", native: "Italiano", country: "IT", locale: "it-IT", printed: true },
	{ code: "pt", native: "Português (Brasil)", country: "BR", locale: "pt-BR", printed: true },
	{ code: "ro", native: "Română", country: "RO", locale: "ro-RO", printed: false },
	{ code: "pl", native: "Polski", country: "PL", locale: "pl-PL", printed: false },
	{ code: "nl", native: "Nederlands", country: "NL", locale: "nl-NL", printed: false },
	{ code: "ru", native: "Русский", country: "RU", locale: "ru-RU", printed: true },
	{ code: "uk", native: "Українська", country: "UA", locale: "uk-UA", printed: false },
	{ code: "ja", native: "日本語", country: "JP", locale: "ja-JP", printed: true },
	{ code: "ko", native: "한국어", country: "KR", locale: "ko-KR", printed: true },
	{ code: "zhs", native: "简体中文", country: "CN", locale: "zh-Hans-CN", printed: true },
	{ code: "zht", native: "繁體中文", country: "TW", locale: "zh-Hant-TW", printed: true },
];

const BY_CODE = new Map<string, Language>(LANGUAGES.map((i) => [i.code, i]));

export function isLang(x: unknown): x is Lang {
	return typeof x === "string" && BY_CODE.has(x);
}

/** The language of a code; an unknown one, English. */
export function languageInfo(code: string): Language {
	return BY_CODE.get(code) ?? (BY_CODE.get("en") as Language);
}

export function localeOf(lang: Lang): string {
	return languageInfo(lang).locale;
}

/**
 * The languages with cards on Scryfall, in the order of its lists (English first). The name
 * of the Portuguese variant is the short one: on cards it is “Português”.
 */
export const SCRYFALL_LANGUAGES: readonly Language[] = (
	["en", "es", "fr", "de", "it", "pt", "ja", "ko", "ru", "zhs", "zht"] as const
).map((c) => (c === "pt" ? { ...languageInfo(c), native: "Português" } : languageInfo(c)));
