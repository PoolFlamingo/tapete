import type { CardId } from "@/bindings/CardId";
import type { CardView } from "@/bindings/CardView";
import type { PlayerId } from "@/bindings/PlayerId";
import type { PlayerView } from "@/bindings/PlayerView";

/**
 * **The table overview** (screen only): who to fear at a glance. The matrix of commander damage
 * is "received by (row) from (column's commanders)": each commander's damage goes to
 * the player that owns that commander card.
 */
export type DamageMatrix = Record<PlayerId, Record<PlayerId, number>>;

export function damageMatrix(
	players: Record<number, Pick<PlayerView, "commanderDamage"> | undefined>,
	seats: readonly PlayerId[],
	cards: Record<CardId, Pick<CardView, "owner"> | undefined>,
): DamageMatrix {
	const out: DamageMatrix = {};
	for (const receiver of seats) {
		const row: Record<PlayerId, number> = {};
		for (const [cid, n] of Object.entries(players[receiver]?.commanderDamage ?? {})) {
			const owner = cards[Number(cid)]?.owner;
			if (owner === undefined || n <= 0) continue;
			row[owner] = (row[owner] ?? 0) + n;
		}
		out[receiver] = row;
	}
	return out;
}
