import type { Note } from "@/bindings/Note";
import type { PlayerId } from "@/bindings/PlayerId";

/**
 * **Cuentas de las notas**: cómo se reparten en el panel. Quién ve qué lo
 * decide Rust (`VistaGeneral.notas` ya solo trae las que puede leer el que
 * mira); aquí solo se ordenan.
 */

/** Lo más largo que puede ser una nota (el mismo tope que pone Rust). */
export const MAX_NOTE_LENGTH = 200;

export type AuthorNotes = { autor: PlayerId; notas: Note[] };

/**
 * Las notas propias, por orden de creación, y las de los demás agrupadas por
 * jugador en el orden de los asientos.
 */
export function splitNotes(
	notes: readonly Note[],
	me: PlayerId | null,
	seats: readonly PlayerId[],
): { mias: Note[]; ajenas: AuthorNotes[] } {
	const byId = (a: Note, b: Note) => a.id - b.id;
	const ownNotes = notes.filter((n) => n.autor === me).sort(byId);
	const others: AuthorNotes[] = [];
	for (const author of seats) {
		if (author === me) continue;
		const byAuthor = notes.filter((n) => n.autor === author).sort(byId);
		if (byAuthor.length > 0) others.push({ autor: author, notas: byAuthor });
	}
	return { mias: ownNotes, ajenas: others };
}
