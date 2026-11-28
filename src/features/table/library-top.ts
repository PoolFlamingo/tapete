import type { CardView } from "@/bindings/CardView";
import type { PlayerId } from "@/bindings/PlayerId";
import type { Table } from "@/stores/table-store";

/**
 * The top card of `player`'s library, **if it is painted face up**: when playing
 * with the top card revealed, or when it has just been revealed ("Reveal top
 * card", which leaves it seen by everyone until it moves or is shuffled).
 * Looking at it (look, scry) does not show it on the table.
 */
export function revealedTopCard(
	m: Pick<Table, "jugadores" | "zonas" | "cartas">,
	player: PlayerId,
): CardView | null {
	const id = m.zonas[`${player}:biblioteca`]?.visibles?.find(([i]) => i === 0)?.[1];
	const c = id === undefined ? undefined : m.cartas[id];
	if (!c) return null;
	return m.jugadores[player]?.deArribaRevelada || c.revelada ? c : null;
}
