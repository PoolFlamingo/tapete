import type { CardId } from "@/bindings/CardId";
import type { PlayerId } from "@/bindings/PlayerId";
import { call } from "@/lib/ipc";
import { useNet } from "@/stores/net-store";
import { useUi } from "@/stores/ui-store";
import { createLimiter } from "./limiter";

/**
 * **What this screen tells the others live** (E7): the cursor and the card being
 * dragged (with the board it moves on, because you may be viewing someone
 * else's), and the ring pings. It goes through `table_ghost` and
 * `table_signal`; Rust sends it as datagrams and it does not go through the
 * engine.
 *
 * Only over the network and only whoever plays; the spectator sends nothing. It
 * can be turned off in Settings > Table (then the others' is not seen either).
 */
const dragLimiter = createLimiter(50); // 20 per second
const cursorLimiter = createLimiter(100); // 10 per second

/** Whether this screen sends live movement now. */
export function sendsLive(): boolean {
	const netRole = useNet.getState().papel;
	return (
		(netRole === "anfitrion" || netRole === "jugador") && useUi.getState().mesa.movimientoEnVivo
	);
}

function flush(board: PlayerId, card: CardId | null, others: CardId[], x: number, y: number) {
	void call("table_ghost", { board: board, card: card, more: others, x, y }).catch(() => {});
}

/** How many cards of a multi-card drag are counted (`MAX_MORE` + the first, in Rust). */
export const MAX_DRAGGED = 9;

/**
 * The dragged cards pass through `pos` (0–10,000); `cartas[0]` is the one the
 * pointer carries. `force`: without waiting for the rate.
 */
export function sendDrag(
	board: PlayerId,
	cards: CardId[],
	pos: { x: number; y: number },
	force = false,
) {
	if (cards.length === 0 || !sendsLive() || !dragLimiter(force)) return;
	const [first, ...others] = cards.slice(0, MAX_DRAGGED);
	flush(board, first, others, pos.x, pos.y);
}

/** The cursor is over `pos`; without a card (`force` when releasing what was dragged). */
export function cursor(board: PlayerId, pos: { x: number; y: number }, force = false) {
	if (!sendsLive() || !cursorLimiter(force)) return;
	flush(board, null, [], pos.x, pos.y);
}

/** Pings everyone with a ring on a card or a player (2 s). */
export function sendPing(card: CardId | null, a: PlayerId | null) {
	if (useNet.getState().papel === null || useNet.getState().papel === "espectador") return;
	void call("table_signal", { card: card, a }).catch(() => {});
}
