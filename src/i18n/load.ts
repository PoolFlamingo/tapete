// The interface dictionaries. Each language is a folder (`src/i18n/<code>/`) with one JSON
// per area of the app, and they are merged here. English goes in the main bundle (it is
// everyone's fallback); each of the others is its own chunk loaded when chosen, so as not to
// put all 14 into startup.

import type { Lang } from "@/lib/languages";
import type { Dictionary } from "./types";

// English is the source language (`en/` only adds plural forms) and ships in the
// main bundle; every other language is its own chunk.
const EN_AREAS = import.meta.glob<Dictionary>("./en/*.json", { eager: true, import: "default" });
const LAZY_AREAS = import.meta.glob<Dictionary>(
	["./*/*.json", "!./en/*.json", "!./*/identicas.json"],
	{ import: "default" },
);

/** Merges a language's areas. For a string in two areas the last one wins; `pnpm idiomas` prevents it. */
function mergeAreas(areas: Dictionary[]): Dictionary {
	return Object.assign({}, ...areas);
}

const EN = mergeAreas(Object.values(EN_AREAS));

const loadedByLang = new Map<Lang, Dictionary>([["en", EN]]);

export { EN };

/** The dictionary of `lang`, if already loaded. */
export function loadedDictionary(lang: Lang): Dictionary | undefined {
	return loadedByLang.get(lang);
}

/**
 * Loads the dictionary of `lang` (only once). A language without a dictionary, or one that
 * cannot be loaded, goes without it: `translate` falls back to English.
 */
export async function loadDictionary(lang: Lang): Promise<Dictionary | undefined> {
	const done = loadedByLang.get(lang);
	if (done) return done;
	const load = Object.entries(LAZY_AREAS)
		.filter(([path]) => path.startsWith(`./${lang}/`))
		.map(([, area]) => area());
	if (load.length === 0) return undefined;
	try {
		const dict = mergeAreas(await Promise.all(load));
		loadedByLang.set(lang, dict);
		return dict;
	} catch {
		return undefined;
	}
}
