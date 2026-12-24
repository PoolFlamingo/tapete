import type { CardId } from "@/bindings/CardId";
import type { CardView } from "@/bindings/CardView";
import type { PlayerId } from "@/bindings/PlayerId";
import type { Zone } from "@/bindings/Zone";
import type { Table } from "@/stores/table-store";
import { actingSeat } from "./turn-control-logic";

/**
 * 🔒 In a **local** game (several players on the same machine) everyone looks at
 * the same screen: the hand of whoever does not have the turn is not shown (its
 * backs come out), so that nobody sees what they should not. With the mulligan
 * in progress it is, because each one has to see their hand to decide. Over the
 * network each one only sees their own, so it is not needed. Whoever responds
 * outside their turn (an instant) uncovers it with the curtain (`shown`). A hand
 * revealed to everyone has nothing to cover.
 */
export function handHiddenByTurn(
	m: Pick<Table, "general" | "seats" | "players">,
	board: PlayerId,
	online: boolean,
	shown: PlayerId | null = null,
): boolean {
	if (online || m.seats.length < 2) return false;
	if (m.general?.mulligan != null) return false;
	if (m.players[board]?.handRevealed) return false;
	const active = m.general?.turn.active;
	return active !== undefined && active !== board && shown !== board;
}

/** Of a covered hand, the cards shown to everyone: the curtain does not hide those. */
export function shownToEveryone(ids: CardId[], cards: Table["cards"]): CardId[] {
	return ids.filter((id) => cards[id]?.revealed);
}

/**
 * Who can respond now in a local game: those without the turn and still in the
 * game, in table order starting from the one playing.
 */
export function whoResponds(m: Pick<Table, "general" | "seats" | "players">): PlayerId[] {
	const active = m.general?.turn.active;
	const start = active === undefined ? -1 : m.seats.indexOf(active);
	if (start < 0) return [];
	const n = m.seats.length;
	const order: PlayerId[] = [];
	for (let k = 1; k < n; k++) {
		const j = m.seats[(start + k) % n];
		if (j !== undefined && m.players[j]?.eliminated === null) order.push(j);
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
	m: Pick<Table, "general" | "seats" | "players" | "me">,
): PlayerId | null {
	const active = m.general?.turn.active;
	const who = whoResponds(m);
	if (m.me === null || m.me === active) return who[0] ?? null;
	return who[who.indexOf(m.me) + 1] ?? active ?? null;
}

/**
 * A battlefield card I do not control, with the others' battlefield protected
 * (`Options.campoAjenoProtegido`, over the network): Rust does not let you touch
 * it, so the screen neither drags it nor offers what would be rejected. You only
 * look or take control. While I control someone's turn and look at their board,
 * I play as them (`actingSeat`).
 */
export function othersBattlefield(
	m: Pick<Table, "options" | "me"> & { general?: Table["general"]; watching?: PlayerId | null },
	c: Pick<CardView, "zone" | "controller">,
): boolean {
	return (
		m.options?.othersBattlefieldProtected === true &&
		c.zone.type === "owned" &&
		c.zone.zone === "battlefield" &&
		c.controller !== actingSeat(m)
	);
}

const PUBLIC_ZONES = new Set<Zone>([
	"battlefield",
	"graveyard",
	"exile",
	"command",
	"ongoingSchemes",
]);

/**
 * Can `m.yo` show or cover this card again? The same rule as the engine's
 * `resolve::shows_it`: one in a hand, library or sideboard, its owner; a
 * face-down one on the battlefield, whoever controls it; a face-down one in
 * exile, its owner. Having seen it does not allow passing it on to others or
 * covering it.
 */
export function showsIt(
	m: Pick<Table, "options" | "me"> & { general?: Table["general"]; watching?: PlayerId | null },
	c: Pick<CardView, "zone" | "controller" | "owner" | "faceDown">,
): boolean {
	if (m.options?.everyoneTouchesEverything === true) return true;
	// While I control someone's turn, on their board I show and cover as them.
	const me = actingSeat(m);
	if (c.zone.type !== "owned") return !c.faceDown;
	if (c.zone.zone === "battlefield") return !c.faceDown || c.controller === me;
	if (PUBLIC_ZONES.has(c.zone.zone)) return !c.faceDown || c.owner === me;
	return c.zone.player === me;
}
