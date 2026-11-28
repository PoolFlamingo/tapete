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
	codigo: Lang;
	/** The name in its language. */
	nativo: string;
	/** ISO code of its flag's country. */
	pais: string;
	/** BCP-47, for `Intl` and `<html lang>`. */
	locale: string;
	/** Whether Scryfall has cards printed in this language. */
	impresas: boolean;
};

export const LANGUAGES: readonly Language[] = [
	{ codigo: "es", nativo: "Español", pais: "ES", locale: "es-ES", impresas: true },
	{ codigo: "en", nativo: "English", pais: "GB", locale: "en-GB", impresas: true },
	{ codigo: "fr", nativo: "Français", pais: "FR", locale: "fr-FR", impresas: true },
	{ codigo: "de", nativo: "Deutsch", pais: "DE", locale: "de-DE", impresas: true },
	{ codigo: "it", nativo: "Italiano", pais: "IT", locale: "it-IT", impresas: true },
	{ codigo: "pt", nativo: "Português (Brasil)", pais: "BR", locale: "pt-BR", impresas: true },
	{ codigo: "ro", nativo: "Română", pais: "RO", locale: "ro-RO", impresas: false },
	{ codigo: "pl", nativo: "Polski", pais: "PL", locale: "pl-PL", impresas: false },
	{ codigo: "nl", nativo: "Nederlands", pais: "NL", locale: "nl-NL", impresas: false },
	{ codigo: "ru", nativo: "Русский", pais: "RU", locale: "ru-RU", impresas: true },
	{ codigo: "uk", nativo: "Українська", pais: "UA", locale: "uk-UA", impresas: false },
	{ codigo: "ja", nativo: "日本語", pais: "JP", locale: "ja-JP", impresas: true },
	{ codigo: "ko", nativo: "한국어", pais: "KR", locale: "ko-KR", impresas: true },
	{ codigo: "zhs", nativo: "简体中文", pais: "CN", locale: "zh-Hans-CN", impresas: true },
	{ codigo: "zht", nativo: "繁體中文", pais: "TW", locale: "zh-Hant-TW", impresas: true },
];

const BY_CODE = new Map<string, Language>(LANGUAGES.map((i) => [i.codigo, i]));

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
).map((c) => (c === "pt" ? { ...languageInfo(c), nativo: "Português" } : languageInfo(c)));
