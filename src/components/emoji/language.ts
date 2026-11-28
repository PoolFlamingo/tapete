import type { Lang } from "@/lib/languages";

/**
 * The translations `@emoji-mart/data/i18n` (1.2.1) ships. Of the app's 15, Romanian is
 * missing (it falls back to English) and Traditional Chinese (emoji-mart's Chinese is the
 * Simplified one: it reads the same in both).
 */
export type PickerLanguage =
	| "es"
	| "en"
	| "fr"
	| "de"
	| "it"
	| "pt"
	| "pl"
	| "nl"
	| "ru"
	| "uk"
	| "ja"
	| "ko"
	| "zh";

export function pickerLanguage(lang: Lang): PickerLanguage {
	switch (lang) {
		case "zhs":
		case "zht":
			return "zh";
		case "ro":
			return "en";
		default:
			return lang;
	}
}

/**
 * The picker's translation, from the package (each in its own chunk). 🛑 It must always be
 * passed, in English too: without it, emoji-mart asks its CDN for it.
 */
export async function pickerTranslation(language: PickerLanguage): Promise<unknown> {
	const m = await (() => {
		switch (language) {
			case "es":
				return import("@emoji-mart/data/i18n/es.json");
			case "fr":
				return import("@emoji-mart/data/i18n/fr.json");
			case "de":
				return import("@emoji-mart/data/i18n/de.json");
			case "it":
				return import("@emoji-mart/data/i18n/it.json");
			case "pt":
				return import("@emoji-mart/data/i18n/pt.json");
			case "pl":
				return import("@emoji-mart/data/i18n/pl.json");
			case "nl":
				return import("@emoji-mart/data/i18n/nl.json");
			case "ru":
				return import("@emoji-mart/data/i18n/ru.json");
			case "uk":
				return import("@emoji-mart/data/i18n/uk.json");
			case "ja":
				return import("@emoji-mart/data/i18n/ja.json");
			case "ko":
				return import("@emoji-mart/data/i18n/ko.json");
			case "zh":
				return import("@emoji-mart/data/i18n/zh.json");
			default:
				return import("@emoji-mart/data/i18n/en.json");
		}
	})();
	return m.default;
}
