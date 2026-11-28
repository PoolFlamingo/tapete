import type { Note } from "@/bindings/Note";
import type { PlayerId } from "@/bindings/PlayerId";

/**
 * **Notes logic**: how they are arranged in the panel. Who sees what is decided
 * by Rust (`GeneralView.notas` already only brings those the viewer can read);
 * here they are only ordered.
 */

/** The longest a note can be (the same cap Rust sets). */
export const MAX_NOTE_LENGTH = 200;

export type AuthorNotes = { author: PlayerId; notes: Note[] };

/**
 * Your own notes, by creation order, and the others' grouped by player in seat
 * order.
 */
export function splitNotes(
	notes: readonly Note[],
	me: PlayerId | null,
	seats: readonly PlayerId[],
): { mias: Note[]; foreignOnes: AuthorNotes[] } {
	const byId = (a: Note, b: Note) => a.id - b.id;
	const ownNotes = notes.filter((n) => n.author === me).sort(byId);
	const others: AuthorNotes[] = [];
	for (const author of seats) {
		if (author === me) continue;
		const byAuthor = notes.filter((n) => n.author === author).sort(byId);
		if (byAuthor.length > 0) others.push({ author: author, notes: byAuthor });
	}
	return { mias: ownNotes, foreignOnes: others };
}
