import type { RoomMember } from "@/bindings/RoomMember";

/**
 * **The online waiting room's seats.** The host (id 0) is always the first seat;
 * guests with a deck sit in arrival order and the host can move them around.
 * Spectators do not sit, nor do those who have not sent their deck yet (they are
 * left out on start).
 */

/** The host's id in the room. */
export const HOST_ID = 0;

/** Those who would sit now: the host and the players with a deck. */
export function seatedIds(room: RoomMember[]): number[] {
	return room
		.filter((j) => j.id === HOST_ID || (j.rol === "jugador" && j.deck !== null))
		.map((j) => j.id);
}

/**
 * The previous seat order, updated with who is there now: those still present
 * stay (in their place), new ones go at the end and the host, first. `quitados`
 * are the previous positions of those who left, highest to lowest (to adjust
 * "who starts" and the archenemy).
 */
export function syncSeats(
	previous: number[],
	now: number[],
): { ids: number[]; quitados: number[] } {
	const has = new Set(now);
	const removed = previous
		.map((id, i) => (has.has(id) ? -1 : i))
		.filter((i) => i >= 0)
		.reverse();
	const staying = previous.filter((id) => has.has(id));
	const added = now.filter((id) => !staying.includes(id));
	const ids = [...staying, ...added];
	// The host, in front.
	const withoutHost = ids.filter((id) => id !== HOST_ID);
	return {
		ids: ids.includes(HOST_ID) ? [HOST_ID, ...withoutHost] : withoutHost,
		quitados: removed,
	};
}

/** Is it the same order? (So as not to repaint without changes.) */
export function sameOrder(a: number[], b: number[]): boolean {
	return a.length === b.length && a.every((x, i) => x === b[i]);
}
