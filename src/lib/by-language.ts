import type { ByLang } from "@/bindings/ByLang";
import type { CardData } from "@/bindings/CardData";
import type { DesignLang } from "@/bindings/DesignLang";
import type { FaceTexts } from "@/bindings/FaceTexts";

/**
 * A design's per-language values (Rust's `ByLang`). `ts-rs` only sees `es` and `en` (the ones
 * always present); the other languages go in the same shape, `{ es, en, fr?, … }`, and are
 * read and written with these functions.
 */
type ByLanguage<T> = ByLang<T> & Partial<Record<DesignLang, T>>;

/** Whether `lang` has its own value (`es` and `en` always do). */
export function hasLanguage<T>(v: ByLang<T>, lang: DesignLang): boolean {
	return (v as ByLanguage<T>)[lang] !== undefined;
}

/** The value of `lang`; without one, the English one (like `ByLang::get` in Rust). */
export function byLanguage<T>(v: ByLang<T>, lang: DesignLang): T {
	return (v as ByLanguage<T>)[lang] ?? v.en;
}

/** The same `ByLang` with `lang` changed. */
export function withLanguage<T>(v: ByLang<T>, lang: DesignLang, value: T): ByLang<T> {
	return { ...v, [lang]: value } as ByLang<T>;
}

const NO_TEXTS: FaceTexts = { name: "", flavor: "" };

/**
 * A face's texts in `lang`. Like `FaceDesign::texts` in Rust: a language other than Spanish
 * or English takes nothing from English.
 */
export function textsFor(v: ByLang<FaceTexts>, lang: DesignLang): FaceTexts {
	return (v as ByLanguage<FaceTexts>)[lang] ?? NO_TEXTS;
}

/** Whether the `lang` text is the English Oracle (like `CardData::is_textless_in`). */
export function lacksTextIn(c: CardData, lang: DesignLang): boolean {
	if (lang === "es") return c.textlessEs;
	if (lang === "en") return false;
	return (c.textless ?? []).includes(lang) || c.faces.some((f) => !hasLanguage(f.rules, lang));
}
