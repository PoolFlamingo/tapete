// Los diccionarios de la interfaz. Cada idioma es una carpeta (`src/i18n/<código>/`)
// con un JSON por área de la app, y aquí se funden. El inglés va en el paquete
// principal (es el respaldo de todos); cada uno de los demás es un trozo aparte
// que se carga al elegirlo, para no meter los 14 en el arranque.

import type { Lang } from "@/lib/languages";
import type { Dictionary } from "./types";

// English is the source language (`en/` only adds plural forms) and ships in the
// main bundle; every other language is its own chunk.
const EN_AREAS = import.meta.glob<Dictionary>("./en/*.json", { eager: true, import: "default" });
const LAZY_AREAS = import.meta.glob<Dictionary>(
	["./*/*.json", "!./en/*.json", "!./*/identicas.json"],
	{ import: "default" },
);

/** Une las áreas de un idioma. Una cadena en dos áreas gana la última; `pnpm idiomas` lo impide. */
function mergeAreas(areas: Dictionary[]): Dictionary {
	return Object.assign({}, ...areas);
}

const EN = mergeAreas(Object.values(EN_AREAS));

const loadedByLang = new Map<Lang, Dictionary>([["en", EN]]);

export { EN };

/** El diccionario de `lang`, si ya está cargado. */
export function loadedDictionary(lang: Lang): Dictionary | undefined {
	return loadedByLang.get(lang);
}

/**
 * Carga el diccionario de `lang` (una sola vez). Un idioma sin diccionario, o
 * uno que no se pueda cargar, se queda sin él: `traducir` cae al inglés.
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
