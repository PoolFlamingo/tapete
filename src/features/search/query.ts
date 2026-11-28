import type { CardFilters } from "@/bindings/CardFilters";

export const DEFAULT_FILTERS: CardFilters = {
	text: "",
	exact: false,
	colors: [],
	colorMode: "includes",
	kind: null,
	rarities: [],
	format: null,
	cost: null,
	set: null,
	language: null,
	order: "name",
	descending: false,
	uniqueness: "cards",
};

/** Has anything been asked for? (With no text or filters there is nothing to search for.) */
export function hasCriteria(f: CardFilters): boolean {
	return f.text.trim().length > 0 || countFilters(f) > 0;
}

/** How many filters are set (the number on the “Filters” button), not counting the order. */
export function countFilters(f: CardFilters): number {
	return [
		f.colors.length > 0,
		f.kind,
		f.rarities.length > 0,
		f.format,
		f.cost,
		f.set?.trim(),
		f.language,
	].filter(Boolean).length;
}

/**
 * The filters without the text: changing them searches on its own; the text, on pressing “Search”.
 */
export function filtersKey({ text: _, exact: __, ...rest }: CardFilters): string {
	return JSON.stringify(rest);
}

/** A chunk of rules text: letters or a symbol (`{T}`, `{2/W}`…), without the braces. */
type Chunk = { symbol: false; text: string } | { symbol: true; text: string };

/** Splits a Scryfall text into letters and symbols. */
export function splitSymbols(text: string): Chunk[] {
	const chunks: Chunk[] = [];
	let from = 0;
	for (const m of text.matchAll(/\{([^{}]+)\}/g)) {
		if (m.index > from) chunks.push({ symbol: false, text: text.slice(from, m.index) });
		chunks.push({ symbol: true, text: m[1] });
		from = m.index + m[0].length;
	}
	if (from < text.length) chunks.push({ symbol: false, text: text.slice(from) });
	return chunks;
}
