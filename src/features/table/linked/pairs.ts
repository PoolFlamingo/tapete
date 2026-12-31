import type { CardId } from "@/bindings/CardId";
import type { CardView } from "@/bindings/CardView";
import type { Table } from "@/stores/table-store";
import { creaturesOf } from "../combat-logic";
import { isOnBattlefield } from "./logic";

/**
 * **Paired creatures** (Soulbond; pure logic). The engine keeps the pairs, gives both what either
 * says and undoes them when they no longer hold (`table_engine::linked::pairs`); here, which ones
 * can be paired and when it is offered.
 */

type Pairs = readonly (readonly [CardId, CardId])[] | undefined;
type Cards = Table["cards"];

export function partnerOf(pairs: Pairs, id: CardId): CardId | null {
	for (const [a, b] of pairs ?? []) {
		if (a === id) return b;
		if (b === id) return a;
	}
	return null;
}

/** Whether a card has Soulbond (face down it has nothing). */
export function hasSoulbond(c: CardView | undefined): boolean {
	const info = c?.faceDown ? undefined : c?.origin?.info;
	return info?.pairText != null || info?.keywords.includes("Soulbond") === true;
}

/** Whether it is a creature of `me` that nobody is paired with. */
export function isUnpaired(c: CardView | undefined, cards: Cards, pairs: Pairs, me: number) {
	return (
		c !== undefined &&
		!c.phasedOut &&
		c.groupedUnder === null &&
		partnerOf(pairs, c.id) === null &&
		creaturesOf([c.id], cards, me).length > 0
	);
}

/** The creatures a card can be paired with now. */
export function matesOf(id: CardId, cards: Cards, pairs: Pairs, me: number): CardId[] {
	if (!isUnpaired(cards[id], cards, pairs, me)) return [];
	return Object.values(cards)
		.filter((c) => c !== undefined && c.id !== id && isUnpaired(c, cards, pairs, me))
		.map((c) => (c as CardView).id);
}

/** A pair to offer: the card with Soulbond and with whom, or `null` if it is to be chosen. */
export type OfferedPair = { card: CardId; pair: CardId | null };

/**
 * The pairs that the change from one view to the next offers to `me`: by the rules, when the one
 * with Soulbond enters (with any other) and when another creature does (with that one).
 */
export function pairsOfferedBy(prev: Table, next: Table, me: number | null): OfferedPair[] {
	if (me === null || prev.cards === next.cards) return [];
	const pairs = next.general?.pairs;
	const entered = Object.values(next.cards).filter(
		(c): c is CardView =>
			c !== undefined &&
			isOnBattlefield(c) &&
			!isOnBattlefield(prev.cards[c.id]) &&
			isUnpaired(c, next.cards, pairs, me),
	);
	if (entered.length === 0) return [];
	const out: OfferedPair[] = [];
	for (const c of entered) {
		if (!hasSoulbond(c)) continue;
		const mates = matesOf(c.id, next.cards, pairs, me);
		if (mates.length > 0) out.push({ card: c.id, pair: mates.length === 1 ? mates[0] : null });
	}
	const others = entered.filter((c) => !hasSoulbond(c));
	const [first] = others;
	if (!first) return out;
	for (const c of Object.values(next.cards)) {
		if (!c || !hasSoulbond(c) || out.some((x) => x.card === c.id)) continue;
		if (!isUnpaired(c, next.cards, pairs, me)) continue;
		out.push({ card: c.id, pair: others.length === 1 ? first.id : null });
	}
	return out;
}
