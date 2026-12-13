import { create } from "zustand";
import type { CardId } from "@/bindings/CardId";
import type { CardView } from "@/bindings/CardView";
import type { PlayerId } from "@/bindings/PlayerId";
import type { HandSort } from "@/stores/ui-store";
import { handCardType, handCost, TYPES } from "./mobile/hand-logic";

/**
 * **The order of one's own hand, on screen only.** The engine keeps the hand in
 * the order the cards arrived and nobody else sees it, so sorting it is not an
 * action (it would fill the log): the screen shows it by a criterion (mana
 * value, type, colour, name; `table.handSort`, remembered) or as it was dragged
 * («manual», kept while the app lasts). What arrives new goes at the end.
 */

type HandCard = Pick<CardView, "id" | "origin">;

/** The colour order: white, blue, black, red, green; then multicolour, colourless and lands. */
const COLOUR_ORDER = ["W", "U", "B", "R", "G"];

function colourKey(c: HandCard): number {
	const i = c.origin?.info;
	if (!i) return 99;
	if (i.isLand) return 8;
	if (i.colors.length === 0) return 7;
	if (i.colors.length > 1) return 6;
	const k = COLOUR_ORDER.indexOf(i.colors[0] ?? "");
	return k < 0 ? 7 : k;
}

/** Lands first (as in the mobile hand), then by mana value. */
function costKey(c: HandCard): number {
	if (!c.origin) return 999;
	const cost = handCost(c);
	return cost === null ? -1 : Math.round((c.origin.info.cmcTenths ?? 0) / 10);
}

function typeKey(c: HandCard): number {
	return c.origin ? TYPES.indexOf(handCardType(c)) : 999;
}

const name = (c: HandCard) => c.origin?.name ?? "";

/**
 * The hand as it is shown: `ids` (the engine's order) sorted by `sort` or, by
 * hand, by `manual` (what is not in it goes at the end, in the engine's order).
 * The ties keep the engine's order.
 */
export function sortHand(
	ids: readonly CardId[],
	cards: Record<number, HandCard | undefined>,
	sort: HandSort,
	manual: readonly CardId[] | undefined,
	locale?: string,
): CardId[] {
	const index = new Map(ids.map((id, i) => [id, i]));
	if (sort === "manual") {
		if (!manual || manual.length === 0) return [...ids];
		const placed = new Map(manual.map((id, i) => [id, i]));
		const key = (id: CardId) => placed.get(id) ?? manual.length + (index.get(id) ?? 0);
		return [...ids].sort((a, b) => key(a) - key(b));
	}
	const card = (id: CardId): HandCard => cards[id] ?? { id, origin: null };
	const compare = (a: HandCard, b: HandCard): number => {
		const byName = () => name(a).localeCompare(name(b), locale);
		switch (sort) {
			case "cost":
				return costKey(a) - costKey(b) || byName();
			case "type":
				return typeKey(a) - typeKey(b) || costKey(a) - costKey(b) || byName();
			case "colour":
				return colourKey(a) - colourKey(b) || costKey(a) - costKey(b) || byName();
			case "name":
				return byName();
		}
	};
	return [...ids].sort(
		(a, b) => compare(card(a), card(b)) || (index.get(a) ?? 0) - (index.get(b) ?? 0),
	);
}

/**
 * The manual order after dropping `moved` (in the order they were carried) so
 * that they end up at `at` (a position of `shown`, the hand as it is seen
 * without them counting).
 */
export function dropInHand(
	shown: readonly CardId[],
	moved: readonly CardId[],
	at: number,
): CardId[] {
	const rest = shown.filter((id) => !moved.includes(id));
	const i = Math.max(0, Math.min(rest.length, at));
	return [...rest.slice(0, i), ...moved, ...rest.slice(i)];
}

/**
 * Where a card dropped at `x` falls in a hand whose cards (without those being
 * carried) have their centres at `centres`: before the first one whose centre is
 * to its right.
 */
export function slotAt(centres: readonly number[], x: number): number {
	const i = centres.findIndex((c) => x < c);
	return i < 0 ? centres.length : i;
}

/** The manual order of each player's hand and of the boards, as long as the app lasts. */
type Arrangement = {
	hands: Record<PlayerId, CardId[]>;
	setHand: (player: PlayerId, ids: CardId[]) => void;
};

export const useHandOrder = create<Arrangement>((set) => ({
	hands: {},
	setHand: (player, ids) => set((s) => ({ hands: { ...s.hands, [player]: ids } })),
}));
