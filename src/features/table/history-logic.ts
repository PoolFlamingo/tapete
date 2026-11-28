import type { Format } from "@/bindings/Format";
import type { GameRow } from "@/bindings/GameRow";

/**
 * **Cuentas del historial general** (J1): filtrar las partidas que ya están
 * cargadas. Rust pagina y ordena (`all_games`); aquí solo lo que decide
 * qué filas se enseñan con lo que el usuario ha escrito o elegido.
 */

export type OutcomeFilter = "todas" | "ganadas" | "perdidas";

export type HistoryFilter = {
	/** Se busca en nombres de jugador, decks, listas y la nota. */
	texto: string;
	resultado: OutcomeFilter;
	formato: Format | "todos";
};

export const EMPTY_FILTER: HistoryFilter = { texto: "", resultado: "todas", formato: "todos" };

/** Cuántos asientos se enseñan en cada fila antes del «y N más». */
export const MAX_ROW_SEATS = 4;

/** Sin tildes ni mayúsculas, para que «Cien» encuentre «cien» y «Ent» a «Ént». */
function plainText(s: string): string {
	return s
		.normalize("NFD")
		.replace(/\p{Diacritic}/gu, "")
		.toLowerCase();
}

/** Todo lo que se puede buscar en una partida, en una sola cadena. */
export function searchableText(f: GameRow): string {
	return plainText(
		[...f.jugadores.flatMap((j) => [j.nombre, j.deck, j.lista]), f.nota]
			.filter((x) => x.length > 0)
			.join("\n"),
	);
}

/** Cada palabra escrita tiene que aparecer (en cualquier orden). */
export function matchesText(f: GameRow, text: string): boolean {
	const words = plainText(text).split(/\s+/).filter(Boolean);
	if (words.length === 0) return true;
	const t = searchableText(f);
	return words.every((p) => t.includes(p));
}

/**
 * Las filas que cumplen el filtro. «Perdidas» son las de un deck tuyo que no
 * ganó; una partida sin deck tuyo (puesto 0: un invitado en red) no cuenta
 * ni como ganada ni como perdida.
 */
export function filterGames(rows: readonly GameRow[], f: HistoryFilter): GameRow[] {
	return rows.filter((p) => {
		if (f.formato !== "todos" && p.formato !== f.formato) return false;
		if (f.resultado === "ganadas" && !p.gano) return false;
		if (f.resultado === "perdidas" && (p.gano || p.puesto === 0)) return false;
		return matchesText(p, f.texto);
	});
}

/** Cuántas de estas partidas ganó alguno de tus decks. */
export function winsOf(rows: readonly GameRow[]): number {
	return rows.filter((p) => p.gano).length;
}

/** ¿Hay algún filtro puesto? */
export function hasFilter(f: HistoryFilter): boolean {
	return f.texto.trim() !== "" || f.resultado !== "todas" || f.formato !== "todos";
}
