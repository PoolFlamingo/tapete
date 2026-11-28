// Los diccionarios de la interfaz. Cada idioma es una carpeta (`src/i18n/<código>/`)
// con un JSON por área de la app, y aquí se funden. El inglés va en el paquete
// principal (es el respaldo de todos); cada uno de los demás es un trozo aparte
// que se carga al elegirlo, para no meter los 14 en el arranque.

import type { Lang } from "@/lib/languages";
import PLURALES_ES from "./plurales-es.json";
import type { Dictionary } from "./types";

const EN_AREAS = import.meta.glob<Dictionary>("./en/*.json", { eager: true, import: "default" });
// El español (`es/`) no se carga: es la fuente, y `pnpm idiomas` la comprueba.
// Solo sus plurales (`plurales-es.json`: «1 carta» frente a «2 cartas»), que la
// cadena fuente no puede decir sola.
const LAZY_AREAS = import.meta.glob<Dictionary>(
	["./*/*.json", "!./en/*.json", "!./es/*.json", "!./*/identicas.json"],
	{ import: "default" },
);

/** Une las áreas de un idioma. Una cadena en dos áreas gana la última; `pnpm idiomas` lo impide. */
function mergeAreas(areas: Dictionary[]): Dictionary {
	return Object.assign({}, ...areas);
}

const EN = mergeAreas(Object.values(EN_AREAS));

const loadedByLang = new Map<Lang, Dictionary>([
	["en", EN],
	["es", PLURALES_ES as Dictionary],
]);

export { EN };

/** El diccionario de `lang`, si ya está cargado (el del español solo lleva sus plurales). */
export function loadedDictionary(lang: Lang): Dictionary | undefined {
	return loadedByLang.get(lang);
}

/**
 * Carga el diccionario de `lang` (una sola vez). Un idioma sin diccionario, o
 * uno que no se pueda cargar, se queda sin él: `traducir` cae al inglés.
 */
export async function loadDictionary(lang: Lang): Promise<Dictionary | undefined> {
	const done = loadedByLang.get(lang);
	if (done || lang === "es") return done;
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
