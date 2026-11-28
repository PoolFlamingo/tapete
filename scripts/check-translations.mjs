#!/usr/bin/env node
// Checks the interface languages (an extended version of judlex's).
//
//   node scripts/check-translations.mjs            # fails if any language is missing something
//   node scripts/check-translations.mjs --detail  # also lists every warning
//
// Each dictionary (`src/i18n/<code>/`, one JSON per area, which `load.ts`
// merges) is indexed by the SOURCE STRING IN ENGLISH, and `t()` falls back to
// English (the source) when it does not find the entry. It is a deliberate
// fallback, but it means that a missing translation is NOT noticed while
// programming: everything compiles and renders, and the gap only shows with the
// app in that language. This script is the way to find out.
//
// Every literal inside `t("…")` and `markForTranslation("…")` counts as "requested".
// For each language it checks (error): that no string is missing, that none is
// in two areas or twice in the same one, that each translation (and each form of
// a plural) carries the same `{x}` as the source string, that each plural has
// all the `Intl.PluralRules` categories of its language and that only strings
// with `{n}` have a plural. It warns (without failing) about the unused ones and
// the ones identical to English. Those that must be the same as English in a
// language ("Deck" in German) go in `src/i18n/<code>/identicas.json` (a list of
// source strings).

import { readdirSync, readFileSync, statSync } from "node:fs";
import { join } from "node:path";
import { fileURLToPath } from "node:url";
import ts from "typescript";

const ROOT = fileURLToPath(new URL("..", import.meta.url));
const I18N = join(ROOT, "src/i18n");

/** What may be the same in English and in another language without being an oversight. */
const ALLOWED_IDENTICAL = new Set([
	"OK",
	"PDF",
	"PNG",
	"JPEG",
	"WebP",
	"TIFF",
	"BMP",
	"Scryfall",
	"Moxfield",
	"MTGO",
	"Arena",
	"MTGJSON",
	"Cockatrice",
	"Card Conjurer",
	"tweakcn",
	"Commander",
	"Tapete",
]);

const CATEGORIES = new Set(["zero", "one", "two", "few", "many", "other"]);

function sourceFiles(dir, out = []) {
	for (const name of readdirSync(dir)) {
		if (name === "node_modules" || name.startsWith(".") || name === "bindings") continue;
		const p = join(dir, name);
		if (statSync(p).isDirectory()) sourceFiles(p, out);
		else if (/\.tsx?$/.test(name) && !/\.test\.tsx?$/.test(name)) out.push(p);
	}
	return out;
}

const unescapeLiteral = (s) => s.replace(/\\"/g, '"').replace(/\\n/g, "\n");

/** A `.ts` with nothing but type imports, evaluated to its exports. */
async function importTs(file) {
	const js = ts.transpileModule(readFileSync(file, "utf8"), {
		compilerOptions: { module: ts.ModuleKind.ESNext, target: ts.ScriptTarget.ES2022 },
	}).outputText;
	return import(`data:text/javascript;base64,${Buffer.from(js).toString("base64")}`);
}

/** What the app asks to translate: string → file where it was first requested. */
export function readRequested(root = ROOT) {
	const requested = new Map();
	for (const f of sourceFiles(join(root, "src"))) {
		if (f.startsWith(I18N)) continue;
		const text = readFileSync(f, "utf8");
		const patterns = [
			/\bt\(\s*"((?:[^"\\]|\\.)*)"/g,
			/\b(?:markForTranslation|paraTraducir)\(\s*"((?:[^"\\]|\\.)*)"/g,
		];
		for (const re of patterns) {
			for (const m of text.matchAll(re)) {
				const k = unescapeLiteral(m[1]);
				if (!requested.has(k)) requested.set(k, f.slice(root.length));
			}
		}
	}
	return requested;
}

/** The codes of `src/lib/languages.ts` and their locale. */
export async function readLanguageTable() {
	const { LANGUAGES } = await importTs(join(ROOT, "src/lib/languages.ts"));
	return LANGUAGES.map((i) => ({ code: i.code, locale: i.locale }));
}

/**
 * The dictionaries on disk: code → { areas: { area: object }, identical,
 * duplicates }. Each area is an `<area>.json` in the language folder.
 * `duplicates` are the strings that appear twice in the same file:
 * `JSON.parse` swallows them silently (the previous TS did not let them through).
 */
export function readDictionaries(dir = I18N) {
	const out = {};
	for (const code of readdirSync(dir)) {
		const p = join(dir, code);
		if (!statSync(p).isDirectory() || code.startsWith("_")) continue;
		const areas = {};
		const duplicates = [];
		for (const f of readdirSync(p)) {
			if (f === "identicas.json" || !f.endsWith(".json")) continue;
			const area = f.replace(/\.json$/, "");
			const text = readFileSync(join(p, f), "utf8");
			areas[area] = JSON.parse(text);
			const seen = new Set();
			for (const m of text.matchAll(/^\t"((?:[^"\\]|\\.)*)"\s*:/gm)) {
				if (seen.has(m[1])) duplicates.push(`duplicated in ${area}: "${unescapeLiteral(m[1])}"`);
				seen.add(m[1]);
			}
		}
		let identical = [];
		try {
			identical = JSON.parse(readFileSync(join(p, "identicas.json"), "utf8"));
		} catch {
			/* no exceptions */
		}
		out[code] = { areas, identical, duplicates };
	}
	return out;
}

const placeholders = (s) => [...s.matchAll(/\{([^{}\s]*)\}/g)].map((m) => m[1]).sort();
const sameList = (a, b) => a.length === b.length && a.every((x, i) => x === b[i]);

/**
 * Checks one language. Returns `{ errors, warnings, total }` (lists of
 * texts). `en` is the merged English dictionary, for the "identical" warning.
 */
export function checkLanguage({
	code,
	locale,
	areas,
	duplicates = [],
	requested,
	areasEn,
	en,
	identical = [],
}) {
	const allowed = new Set(identical);
	const errors = [...duplicates];
	const warnings = [];
	const merged = new Map();
	for (const [area, dict] of Object.entries(areas)) {
		for (const [k, v] of Object.entries(dict)) {
			if (merged.has(k)) errors.push(`in two areas (${merged.get(k).area} and ${area}): "${k}"`);
			else merged.set(k, { area, v });
		}
	}
	for (const area of areasEn) {
		if (!(area in areas)) errors.push(`missing area ${area}.json`);
	}
	const categories = new Intl.PluralRules(locale).resolvedOptions().pluralCategories;
	for (const [k, origin] of requested) {
		if (!merged.has(k)) errors.push(`missing "${k}"  ← ${origin}`);
	}
	// English is the source: its entry is the string itself, or its plural forms.
	if (code === "en") {
		for (const [k, { v }] of merged) {
			const source = typeof v === "string" ? v : v?.other;
			if (source !== k.split("##")[0]) errors.push(`in en the value must be the source: "${k}"`);
		}
	}
	for (const [k, { v }] of merged) {
		if (!requested.has(k)) {
			warnings.push(`unused "${k}"`);
			continue;
		}
		const expected = placeholders(k);
		if (typeof v === "string") {
			if (!sameList(placeholders(v), expected))
				errors.push(`different placeholders in "${k}": "${v}"`);
			const english = en?.[k];
			if (
				code !== "en" &&
				typeof english === "string" &&
				v === english &&
				english !== k &&
				/\p{L}/u.test(v.replace(/\{[^}]*\}/g, "")) &&
				!ALLOWED_IDENTICAL.has(v) &&
				!allowed.has(k)
			)
				warnings.push(`same as English: "${k}" → "${v}"`);
			continue;
		}
		if (!v || typeof v !== "object" || typeof v.other !== "string") {
			errors.push(`invalid value in "${k}"`);
			continue;
		}
		if (!expected.includes("n")) errors.push(`plural in a string without {n}: "${k}"`);
		for (const [cat, form] of Object.entries(v)) {
			if (!CATEGORIES.has(cat) || !categories.includes(cat))
				errors.push(`plural category «${cat}» that ${code} does not have: "${k}"`);
			else if (!sameList(placeholders(form), expected))
				errors.push(`different placeholders in "${k}" (${cat}): "${form}"`);
		}
		for (const cat of categories) {
			if (!(cat in v)) errors.push(`the plural is missing «${cat}»: "${k}"`);
		}
	}
	return { errors, warnings, total: requested.size };
}

async function main() {
	const detailed = process.argv.includes("--detail");
	const requested = readRequested();
	const table = await readLanguageTable();
	const dicts = readDictionaries();
	const areasEn = Object.keys(dicts.en?.areas ?? {});
	const en = Object.assign({}, ...Object.values(dicts.en?.areas ?? {}));
	let failed = false;
	for (const { code, locale } of table) {
		const d = dicts[code];
		if (!d) {
			failed = true;
			console.error(`✖ ${code}: there is no dictionary (src/i18n/${code}/)`);
			continue;
		}
		const { errors, warnings, total } = checkLanguage({
			code,
			locale,
			...d,
			requested,
			areasEn,
			en,
		});
		const note = warnings.length ? ` (${warnings.length} warning(s))` : "";
		if (errors.length) {
			failed = true;
			console.error(`✖ ${code}: ${errors.length} error(s)${note}`);
			for (const e of errors) console.error(`  ${e}`);
		} else console.log(`✓ ${code}: ${total} strings${note}`);
		if (detailed) for (const w of warnings) console.log(`  · ${w}`);
	}
	for (const code of Object.keys(dicts)) {
		if (!table.some((i) => i.code === code)) {
			failed = true;
			console.error(`✖ ${code}: the folder is not any language of src/lib/languages.ts`);
		}
	}
	if (failed) process.exit(1);
}

if (process.argv[1] && fileURLToPath(import.meta.url) === process.argv[1]) await main();
