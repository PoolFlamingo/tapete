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
	if (ev.change.type !== "action") return true;
	const a = ev.change.action;
	if (a.type === "removeNote" || a.type === "attachNote" || a.type === "reminder") return false;
	if (a.type === "addNote" || a.type === "editNote" || a.type === "noteOnCard") return !a.private;
	return true;
}

function passesTurn(ev: Event): boolean {
	return ev.change.type === "action" && ev.change.action.type === "passTurn";
}

function startsGame(ev: Event): boolean {
	return ev.change.type === "restore" && ev.change.undone === null;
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
 * The card that can be sent "to the stack" from a log line: that of a `move` of
 * a single card to the battlefield that is still there (it was put into play
 * without going through the stack), only among the last lines.
 */
export function cardToStack(
	log: readonly Event[],
	i: number,
	cards: Record<number, CardView | undefined>,
): CardId | null {
	if (i < log.length - STACKABLE_RECENT) return null;
	const c = log[i]?.change;
	if (c?.type !== "action" || c.action.type !== "move") return null;
	const a = c.action;
	if (a.to.zone.type !== "owned" || a.to.zone.zone !== "battlefield" || a.cards.length !== 1)
		return null;
	const id = a.cards[0];
	if (id === undefined) return null;
	const z = cards[id]?.zone;
	return z && z.type === "owned" && z.zone === "battlefield" ? id : null;
}
