import type { ByLang } from "@/bindings/ByLang";
import type { CardData } from "@/bindings/CardData";
import type { DesignLang } from "@/bindings/DesignLang";
import type { FaceTexts } from "@/bindings/FaceTexts";

/**
 * Los valores por idioma de un diseño (`ByLang` de Rust). `ts-rs` solo ve
 * `es` y `en` (los que siempre están); los demás idiomas van en la misma
 * forma, `{ es, en, fr?, … }`, y se leen y escriben con estas funciones.
 */
type ByLanguage<T> = ByLang<T> & Partial<Record<DesignLang, T>>;

/** Si `lang` tiene valor propio (`es` y `en` siempre lo tienen). */
export function hasLanguage<T>(v: ByLang<T>, lang: DesignLang): boolean {
	return (v as ByLanguage<T>)[lang] !== undefined;
}

/** El valor de `lang`; si no tiene, el inglés (como `ByLang::get` en Rust). */
export function byLanguage<T>(v: ByLang<T>, lang: DesignLang): T {
	return (v as ByLanguage<T>)[lang] ?? v.en;
}

/** El mismo `ByLang` con `lang` cambiado. */
export function withLanguage<T>(v: ByLang<T>, lang: DesignLang, value: T): ByLang<T> {
	return { ...v, [lang]: value } as ByLang<T>;
}

const NO_TEXTS: FaceTexts = { name: "", flavor: "" };

/**
 * Los textos de una cara en `lang`. Como `FaceDesign::textos` en Rust: un
 * idioma que no es el español ni el inglés no toma nada del inglés.
 */
export function textsFor(v: ByLang<FaceTexts>, lang: DesignLang): FaceTexts {
	return (v as ByLanguage<FaceTexts>)[lang] ?? NO_TEXTS;
}

/** Si el texto de `lang` es el Oracle en inglés (como `CardData::sin_texto_en`). */
export function lacksTextIn(c: CardData, lang: DesignLang): boolean {
	if (lang === "es") return c.sinTextoEs;
	if (lang === "en") return false;
	return (c.sinTexto ?? []).includes(lang) || c.faces.some((f) => !hasLanguage(f.rules, lang));
}
