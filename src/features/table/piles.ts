import type { CardId } from "@/bindings/CardId";
import type { CardView } from "@/bindings/CardView";
import type { Table } from "@/stores/table-store";

/**
 * **How many cards a pile has.** Tokens that are exactly alike are a single card with `amount`;
 * the rest (lands of different colours, permanents, tokens with different counters) are a base and
 * those `groupedUnder` it, each with its own amount. The menu and the badge must count both:
 * before, a pile of cards had no "Take one" or "Split" because its base has `amount` 1.
 */
export function pileSize(
	m: Pick<Table, "cards">,
	c: Pick<CardView, "id" | "amount" | "groupedUnder">,
): number {
	if (c.groupedUnder !== null) return 1;
	let n = c.amount;
	for (const o of Object.values(m.cards)) if (o?.groupedUnder === c.id) n += o.amount;
	return n;
}

/** The tokens of the same kind piled under this one because they are not alike. */
function otherTokens(m: Pick<Table, "cards">, id: CardId): CardId[] {
	const base = m.cards[id];
	if (!base?.isToken || base.groupedUnder !== null) return [];
	return Object.values(m.cards).flatMap((o) =>
		o?.groupedUnder === id && o.isToken && o.origin?.name === base.origin?.name ? [o.id] : [],
	);
}

/** A pile of tokens that are not all alike: the one on top does not say what the others have. */
export const isMixed = (m: Pick<Table, "cards">, id: CardId) => otherTokens(m, id).length > 0;

/**
 * The cards something is done to when it is done to these: **a pile of tokens is one thing**, alike
 * or not, so tapping it or giving it a counter is for all of them. To touch only one, it is taken
 * out. A pile of real cards is not: there only the one on top is touched (one land is tapped).
 */
export function withTheirPile(m: Pick<Table, "cards">, ids: CardId[]): CardId[] {
	const more = ids.flatMap((id) => otherTokens(m, id));
	return more.length === 0 ? ids : [...new Set([...ids, ...more])];
}
