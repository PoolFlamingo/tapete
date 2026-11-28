import type { CardView } from "@/bindings/CardView";
import type { PlayerId } from "@/bindings/PlayerId";
import type { Table } from "@/stores/table-store";

/**
 * 🔒 In a **local** game (several players on the same machine) everyone looks at
 * the same screen: the hand of whoever does not have the turn is not shown (its
 * backs come out), so that nobody sees what they should not. With the mulligan
 * in progress it is, because each one has to see their hand to decide. Over the
 * network each one only sees their own, so it is not needed. Whoever responds
 * outside their turn (an instant) uncovers it with the curtain (`shown`).
 */
export function handHiddenByTurn(
	m: Pick<Table, "general" | "asientos">,
	board: PlayerId,
	online: boolean,
	shown: PlayerId | null = null,
): boolean {
	if (online || m.asientos.length < 2) return false;
	if (m.general?.mulligan != null) return false;
	const active = m.general?.turno.activo;
	return active !== undefined && active !== board && shown !== board;
}

/**
 * Who can respond now in a local game: those without the turn and still in the
 * game, in table order starting from the one playing.
 */
export function whoResponds(m: Pick<Table, "general" | "asientos" | "jugadores">): PlayerId[] {
	const active = m.general?.turno.activo;
	const start = active === undefined ? -1 : m.asientos.indexOf(active);
	if (start < 0) return [];
	const n = m.asientos.length;
	const order: PlayerId[] = [];
	for (let k = 1; k < n; k++) {
		const j = m.asientos[(start + k) % n];
		if (j !== undefined && m.jugadores[j]?.eliminado === null) order.push(j);
	}
	return order;
}

/**
 * The deck whose playmat is read from the settings for `player`'s board: that of
 * their seat, if known. Over the network only your own is known (Rust leaves the
 * others' empty: the host and each guest, their own). Without it, the playmat
 * the game prepared for that player applies, not mine.
 */
export function boardDeck(deckIds: string[], seats: PlayerId[], player: PlayerId): string | null {
	const i = seats.indexOf(player);
	return i < 0 ? null : deckIds[i] || null;
}

/**
 * Who the respond shortcut switches to viewing: from the turn player, to the
 * first who can respond; from one responder, to the next and, after the last,
 * back to the turn player. This way with several players you reach any of them.
 */
export function nextToRespond(
	m: Pick<Table, "general" | "asientos" | "jugadores" | "yo">,
): PlayerId | null {
	const active = m.general?.turno.activo;
	const who = whoResponds(m);
	if (m.yo === null || m.yo === active) return who[0] ?? null;
	return who[who.indexOf(m.yo) + 1] ?? active ?? null;
}

/**
 * A battlefield card I do not control, with the others' battlefield protected
 * (`Options.campoAjenoProtegido`, over the network): Rust does not let you touch
 * it, so the screen neither drags it nor offers what would be rejected. You only
 * look or take control.
 */
export function othersBattlefield(
	m: Pick<Table, "opciones" | "yo">,
	c: Pick<CardView, "zona" | "controlador">,
): boolean {
	return (
		m.opciones?.campoAjenoProtegido === true &&
		c.zona.tipo === "de" &&
		c.zona.zona === "campo" &&
		c.controlador !== m.yo
	);
}

const PUBLIC_ZONES = new Set(["campo", "cementerio", "exilio", "mando", "planesEnMarcha"]);

/**
 * Can `m.yo` show or cover this card again? The same rule as the engine's
 * `resolve::shows_it`: one in a hand, library or sideboard, its owner; a
 * face-down one on the battlefield, whoever controls it; a face-down one in
 * exile, its owner. Having seen it does not allow passing it on to others or
 * covering it.
 */
export function showsIt(
	m: Pick<Table, "opciones" | "yo">,
	c: Pick<CardView, "zona" | "controlador" | "dueno" | "bocaAbajo">,
): boolean {
	if (m.opciones?.todosTocanTodo === true) return true;
	if (c.zona.tipo !== "de") return !c.bocaAbajo;
	if (c.zona.zona === "campo") return !c.bocaAbajo || c.controlador === m.yo;
	if (PUBLIC_ZONES.has(c.zona.zona)) return !c.bocaAbajo || c.dueno === m.yo;
	return c.zona.jugador === m.yo;
}
