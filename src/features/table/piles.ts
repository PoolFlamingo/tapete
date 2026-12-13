import type { CardView } from "@/bindings/CardView";
import type { Table } from "@/stores/table-store";

/**
 * **How many cards a pile has.** A pile of identical tokens is a single card
 * with `amount`; a pile of real cards (lands of different colours, permanents)
 * is its base and those `groupedUnder` it, each with `amount` 1. The menu and
 * the badge must count both: before, a pile of cards had no "Take one" or
 * "Split" because its base has `amount` 1.
 */
export function pileSize(
	m: Pick<Table, "cards">,
	c: Pick<CardView, "id" | "amount" | "groupedUnder">,
): number {
	if (c.groupedUnder !== null) return 1;
	let under = 0;
	for (const o of Object.values(m.cards)) if (o?.groupedUnder === c.id) under += 1;
	return c.amount + under;
}
