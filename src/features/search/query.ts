import type { CardFilters } from "@/bindings/CardFilters";

export const DEFAULT_FILTERS: CardFilters = {
	texto: "",
	exacto: false,
	colores: [],
	modoColores: "incluye",
	tipo: null,
	rarezas: [],
	formato: null,
	coste: null,
	set: null,
	idioma: null,
	orden: "nombre",
	descendente: false,
	unicas: "cartas",
};

/** Has anything been asked for? (With no text or filters there is nothing to search for.) */
export function hasCriteria(f: CardFilters): boolean {
	return f.texto.trim().length > 0 || countFilters(f) > 0;
}

/** How many filters are set (the number on the “Filters” button), not counting the order. */
export function countFilters(f: CardFilters): number {
	return [
		f.colores.length > 0,
		f.tipo,
		f.rarezas.length > 0,
		f.formato,
		f.coste,
		f.set?.trim(),
		f.idioma,
	].filter(Boolean).length;
}

/**
 * The filters without the text: changing them searches on its own; the text, on pressing “Search”.
 */
export function filtersKey({ texto: _, exacto: __, ...rest }: CardFilters): string {
	return JSON.stringify(rest);
}

/** A chunk of rules text: letters or a symbol (`{T}`, `{2/W}`…), without the braces. */
type Chunk = { simbolo: false; texto: string } | { simbolo: true; texto: string };

/** Splits a Scryfall text into letters and symbols. */
export function splitSymbols(text: string): Chunk[] {
	const chunks: Chunk[] = [];
	let from = 0;
	for (const m of text.matchAll(/\{([^{}]+)\}/g)) {
		if (m.index > from) chunks.push({ simbolo: false, texto: text.slice(from, m.index) });
		chunks.push({ simbolo: true, texto: m[1] });
		from = m.index + m[0].length;
	}
	if (from < text.length) chunks.push({ simbolo: false, texto: text.slice(from) });
	return chunks;
}
