import type { Format } from "@/bindings/Format";
import type { GameRow } from "@/bindings/GameRow";

/**
 * **General history logic** (J1): filtering the games already loaded. Rust
 * paginates and sorts (`all_games`); here there is only what decides which rows
 * are shown with what the user has typed or chosen.
 */

export type OutcomeFilter = "todas" | "ganadas" | "perdidas";

export type HistoryFilter = {
	/** Searches in player names, decks, lists and the note. */
	texto: string;
	resultado: OutcomeFilter;
	formato: Format | "todos";
};

export const EMPTY_FILTER: HistoryFilter = { texto: "", resultado: "todas", formato: "todos" };

/** How many seats are shown in each row before "and N more". */
export const MAX_ROW_SEATS = 4;

/** Without accents or case, so that "Cien" finds "cien" and "Ent" finds "Ént". */
function plainText(s: string): string {
	return s
		.normalize("NFD")
		.replace(/\p{Diacritic}/gu, "")
		.toLowerCase();
}

/** Everything searchable in a game, in a single string. */
export function searchableText(f: GameRow): string {
	return plainText(
		[...f.jugadores.flatMap((j) => [j.nombre, j.deck, j.lista]), f.nota]
			.filter((x) => x.length > 0)
			.join("\n"),
	);
}

/** Each typed word has to appear (in any order). */
export function matchesText(f: GameRow, text: string): boolean {
	const words = plainText(text).split(/\s+/).filter(Boolean);
	if (words.length === 0) return true;
	const t = searchableText(f);
	return words.every((p) => t.includes(p));
}

/**
 * The rows matching the filter. "Lost" are those of a deck of yours that did not
 * win; a game without a deck of yours (place 0: a guest over the network) counts
 * neither as won nor as lost.
 */
export function filterGames(rows: readonly GameRow[], f: HistoryFilter): GameRow[] {
	return rows.filter((p) => {
		if (f.formato !== "todos" && p.formato !== f.formato) return false;
		if (f.resultado === "ganadas" && !p.gano) return false;
		if (f.resultado === "perdidas" && (p.gano || p.puesto === 0)) return false;
		return matchesText(p, f.texto);
	});
}

/** How many of these games one of your decks won. */
export function winsOf(rows: readonly GameRow[]): number {
	return rows.filter((p) => p.gano).length;
}

/** Is any filter set? */
export function hasFilter(f: HistoryFilter): boolean {
	return f.texto.trim() !== "" || f.resultado !== "todas" || f.formato !== "todos";
}
