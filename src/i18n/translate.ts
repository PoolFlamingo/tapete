// Traducir una cadena: funciones puras, sin React, para poder probarlas solas.

import { type Lang, localeOf } from "@/lib/languages";
import type { Dictionary, Plural, Translation } from "./types";

export type Vars = Record<string, string | number>;

const rules = new Map<string, Intl.PluralRules>();
const numberFormats = new Map<string, Intl.NumberFormat>();

function pluralRulesFor(locale: string) {
	let r = rules.get(locale);
	if (!r) {
		r = new Intl.PluralRules(locale);
		rules.set(locale, r);
	}
	return r;
}

function numberFormatFor(locale: string) {
	let f = numberFormats.get(locale);
	if (!f) {
		f = new Intl.NumberFormat(locale);
		numberFormats.set(locale, f);
	}
	return f;
}

/** La forma de un plural para `n`; sin la suya, `other`. */
function pluralForm(p: Plural, n: unknown, locale: string): string {
	if (typeof n !== "number" || !Number.isFinite(n)) return p.other;
	return p[pluralRulesFor(locale).select(n)] ?? p.other;
}

/** Cambia cada `{x}` por su valor; los números, con el formato del idioma. */
export function interpolate(s: string, vars: Vars | undefined, locale: string): string {
	if (!vars) return s;
	return s.replace(/\{(\w+)\}/g, (_, k) => {
		const v = vars[k];
		if (v == null) return `{${k}}`;
		return typeof v === "number" ? numberFormatFor(locale).format(v) : v;
	});
}

/**
 * La cadena `es` en `lang`: del diccionario de ese idioma; si le falta, del
 * inglés (quien usa la app en polaco entiende mejor el inglés que el
 * español); si también falta, el español tal cual.
 */
export function translate(
	es: string,
	lang: Lang,
	vars: Vars | undefined,
	dict: Dictionary | undefined,
	en: Dictionary,
): string {
	let value: Translation | undefined;
	let locale = localeOf(lang);
	// En español vale la fuente; el diccionario solo trae sus plurales.
	if (lang === "es") value = dict?.[es] ?? es;
	else {
		value = dict?.[es];
		if (value === undefined) {
			value = en[es];
			locale = localeOf("en");
		}
		if (value === undefined) {
			value = es;
			locale = localeOf("es");
		}
	}
	const text = typeof value === "string" ? value : pluralForm(value, vars?.n, locale);
	// Los números siempre con el formato del idioma de la interfaz.
	return interpolate(text, vars, localeOf(lang));
}
