import type { CardId } from "@/bindings/CardId";
import type { CardView } from "@/bindings/CardView";
import type { Event } from "@/bindings/Event";

/**
 * **Log logic** (H4): how long each turn took and which lines are offered "To
 * the stack". The text is written by `event-texts.ts`; here only the event list
 * is examined.
 */

/** The bottom-most (most recent) lines that are offered "To the stack". */
export const STACKABLE_RECENT = 8;

/**
 * Whether the event appears in the log. Of notes, only the **public** ones that
 * are written down or changed appear: a private one is not named (neither its
 * text nor that it exists) and deleting a note does not say whether it was one.
 */
export function visibleInLog(ev: Event): boolean {
	if (ev.cambio.tipo !== "accion") return true;
	const a = ev.cambio.accion;
	if (a.que === "quitarNota" || a.que === "atarNota") return false;
	if (a.que === "ponerNota" || a.que === "editarNota" || a.que === "notaEnCarta") return !a.privada;
	return true;
}

function passesTurn(ev: Event): boolean {
	return ev.cambio.tipo === "accion" && ev.cambio.accion.que === "pasarTurno";
}

function startsGame(ev: Event): boolean {
	return ev.cambio.tipo === "restaurar" && ev.cambio.deshecho === null;
}

/**
 * How long the turn closed by event `i` took (in ms): since the previous passed
 * turn or since the game started. `null` if it is not a "pass turn" or if the
 * start is no longer in the list (only the last events are kept).
 */
export function turnDuration(log: readonly Event[], i: number): number | null {
	const ev = log[i];
	if (!ev || !passesTurn(ev)) return null;
	for (let j = i - 1; j >= 0; j--) {
		const before = log[j];
		if (before && (passesTurn(before) || startsGame(before))) {
			return Math.max(0, Number(ev.tMs) - Number(before.tMs));
		}
	}
	const first = log[0];
	if (first && Number(first.seq) === 0 && i > 0) {
		return Math.max(0, Number(ev.tMs) - Number(first.tMs));
	}
	return null;
}

/**
 * The card that can be sent "to the stack" from a log line: that of a `mover` of
 * a single card to the battlefield that is still there (it was put into play
 * without going through the stack), only among the last lines.
 */
export function cardToStack(
	log: readonly Event[],
	i: number,
	cards: Record<number, CardView | undefined>,
): CardId | null {
	if (i < log.length - STACKABLE_RECENT) return null;
	const c = log[i]?.cambio;
	if (c?.tipo !== "accion" || c.accion.que !== "mover") return null;
	const a = c.accion;
	if (a.a.zona.tipo !== "de" || a.a.zona.zona !== "campo" || a.cartas.length !== 1) return null;
	const id = a.cartas[0];
	if (id === undefined) return null;
	const z = cards[id]?.zona;
	return z && z.tipo === "de" && z.zona === "campo" ? id : null;
}
