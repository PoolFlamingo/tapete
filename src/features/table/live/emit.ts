import type { CardId } from "@/bindings/CardId";
import type { PlayerId } from "@/bindings/PlayerId";
import { call } from "@/lib/ipc";
import { useNet } from "@/stores/net-store";
import { useUi } from "@/stores/ui-store";
import { createLimiter } from "./limiter";

/**
 * **Lo que esta pantalla cuenta en vivo a los demás** (E7): el cursor y la
 * carta que se arrastra (con el tablero en el que se mueve, porque se puede
 * estar mirando el de otro), y los avisos con aro. Va por `table_ghost` y
 * `table_signal`; Rust lo manda por datagramas y no pasa por el motor.
 *
 * Solo en red y solo quien juega; el espectador no manda nada. Se puede
 * apagar en Ajustes > Mesa (entonces tampoco se ve lo de los demás).
 */
const dragLimiter = createLimiter(50); // 20 por segundo
const cursorLimiter = createLimiter(100); // 10 por segundo

/** Si esta pantalla manda movimiento en vivo ahora. */
export function sendsLive(): boolean {
	const netRole = useNet.getState().papel;
	return (
		(netRole === "anfitrion" || netRole === "jugador") && useUi.getState().mesa.movimientoEnVivo
	);
}

function flush(board: PlayerId, card: CardId | null, others: CardId[], x: number, y: number) {
	void call("table_ghost", { board: board, card: card, more: others, x, y }).catch(() => {});
}

/** Cuántas cartas de un arrastre de varias se cuentan (`MAX_MAS` + la primera, en Rust). */
export const MAX_DRAGGED = 9;

/**
 * Las cartas arrastradas pasan por `pos` (0–10.000); `cartas[0]` es la que se
 * lleva el puntero. `fuerza`: sin esperar al ritmo.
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

/** El cursor está sobre `pos`; sin carta (`fuerza` al soltar lo arrastrado). */
export function cursor(board: PlayerId, pos: { x: number; y: number }, force = false) {
	if (!sendsLive() || !cursorLimiter(force)) return;
	flush(board, null, [], pos.x, pos.y);
}

/** Avisa a todos con un aro sobre una carta o un jugador (2 s). */
export function sendPing(card: CardId | null, a: PlayerId | null) {
	if (useNet.getState().papel === null || useNet.getState().papel === "espectador") return;
	void call("table_signal", { card: card, a }).catch(() => {});
}
