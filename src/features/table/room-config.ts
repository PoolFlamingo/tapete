import type { RoomMember } from "@/bindings/RoomMember";

/**
 * **Los asientos de la sala de espera en red.** El anfitrión (id 0) siempre
 * es el primer asiento; los invitados con deck se sientan por orden de llegada
 * y el anfitrión puede cambiarlos de sitio. Los que miran no se sientan, ni
 * los que aún no han mandado su deck (se quedan fuera al empezar).
 */

/** El id del anfitrión en la sala. */
export const HOST_ID = 0;

/** Los que se sentarían ahora: el anfitrión y los jugadores con deck. */
export function seatedIds(room: RoomMember[]): number[] {
	return room
		.filter((j) => j.id === HOST_ID || (j.rol === "jugador" && j.deck !== null))
		.map((j) => j.id);
}

/**
 * El orden de asientos de antes, puesto al día con quienes hay ahora: se
 * quedan los que siguen (en su sitio), los nuevos van al final y el
 * anfitrión, el primero. `quitados` son las posiciones de antes de los que
 * se fueron, de mayor a menor (para ajustar «quien empieza» y el archienemigo).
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
	// El anfitrión, delante.
	const withoutHost = ids.filter((id) => id !== HOST_ID);
	return {
		ids: ids.includes(HOST_ID) ? [HOST_ID, ...withoutHost] : withoutHost,
		quitados: removed,
	};
}

/** ¿Es el mismo orden? (Para no volver a pintar sin cambios.) */
export function sameOrder(a: number[], b: number[]): boolean {
	return a.length === b.length && a.every((x, i) => x === b[i]);
}
