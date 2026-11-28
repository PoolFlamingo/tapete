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

/** ¿Se ha pedido algo? (Sin texto ni filtros no hay nada que buscar.) */
export function hasCriteria(f: CardFilters): boolean {
	return f.texto.trim().length > 0 || countFilters(f) > 0;
}

/** Cuántos filtros hay puestos (el número del botón «Filtros»), sin contar el orden. */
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

/** Los filtros sin el texto: cambiarlos busca solo; el texto, al pulsar «Buscar». */
export function filtersKey({ texto: _, exacto: __, ...rest }: CardFilters): string {
	return JSON.stringify(rest);
}

/** Un trozo de texto de reglas: letras o un símbolo (`{T}`, `{2/W}`…), sin las llaves. */
type Chunk = { simbolo: false; texto: string } | { simbolo: true; texto: string };

/** Parte un texto de Scryfall en letras y símbolos. */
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
