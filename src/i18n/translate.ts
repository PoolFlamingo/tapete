// Translating a string: pure functions, without React, so they can be tested on their own.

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

/** The plural form for `n`; without its own, `other`. */
function pluralForm(p: Plural, n: unknown, locale: string): string {
	if (typeof n !== "number" || !Number.isFinite(n)) return p.other;
	return p[pluralRulesFor(locale).select(n)] ?? p.other;
}

/** Replaces each `{x}` with its value; numbers, in the language's format. */
export function interpolate(s: string, vars: Vars | undefined, locale: string): string {
	if (!vars) return s;
	return s.replace(/\{(\w+)\}/g, (_, k) => {
		const v = vars[k];
		if (v == null) return `{${k}}`;
		return typeof v === "number" ? numberFormatFor(locale).format(v) : v;
	});
}

/** A key without its `##context` suffix, which only tells apart equal English texts. */
export function sourceText(key: string): string {
	return key.split("##")[0];
}

/**
 * The source string `key` (English) in `lang`: from that language's dictionary;
 * if missing, from the English one (which only adds plural forms), and finally
 * the key itself.
 */
export function translate(
	key: string,
	lang: Lang,
	vars: Vars | undefined,
	dict: Dictionary | undefined,
	en: Dictionary,
): string {
	let value: Translation | undefined = dict?.[key];
	let locale = localeOf(lang);
	if (value === undefined) {
		value = en[key] ?? sourceText(key);
		locale = localeOf("en");
	}
	const text = typeof value === "string" ? value : pluralForm(value, vars?.n, locale);
	// Numbers always use the interface language's format.
	return interpolate(text, vars, localeOf(lang));
}
