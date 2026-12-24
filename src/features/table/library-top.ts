import type { CardInfo } from "@/bindings/CardInfo";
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
	m: Pick<Table, "players" | "zones" | "cards">,
	player: PlayerId,
): CardView | null {
	const id = m.zones[`${player}:library`]?.visible?.find(([i]) => i === 0)?.[1];
	const c = id === undefined ? undefined : m.cards[id];
	if (!c) return null;
	return m.players[player]?.topRevealed || c.revealed ? c : null;
}

/** Where a card goes when it is played: a land is not cast. */
export const playsTo = (info: Pick<CardInfo, "isLand"> | undefined): "battlefield" | "stack" =>
	info?.isLand ? "battlefield" : "stack";
