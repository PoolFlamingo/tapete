import type { CardId } from "@/bindings/CardId";
import type { CardView } from "@/bindings/CardView";

/**
 * **The whole hand on mobile**, grouped by type or by cost. It only distributes
 * the cards the hand already has (the order within each group is the hand's);
 * what can be done with them is still up to the engine.
 */

export type HandGrouping = "type" | "cost";

/** The groups by type, in the order they are shown. */
export const TYPES = [
	"land",
	"creature",
	"planeswalker",
	"instant",
	"sorcery",
	"artifact",
	"enchantment",
	"battle",
	"other",
] as const;
export type HandCardType = (typeof TYPES)[number];

/** From this mana value, they all go to the same group ("7 or more"). */
export const MAX_COST = 7;

type HandCard = Pick<CardView, "id" | "origin">;

/** A card's group by type: the first that fits (an artifact creature is a creature). */
export function handCardType(c: HandCard): HandCardType {
	const i = c.origin?.info;
	if (!i) return "other";
	// Of a double-faced card the front one counts.
	const t = (i.kind ?? "").toLowerCase().split(" // ")[0] ?? "";
	if (i.isLand) return "land";
	if (i.isCreature) return "creature";
	if (t.includes("planeswalker")) return "planeswalker";
	if (t.includes("instant")) return "instant";
	if (t.includes("sorcery")) return "sorcery";
	if (t.includes("artifact")) return "artifact";
	if (t.includes("enchantment")) return "enchantment";
	if (t.includes("battle")) return "battle";
	return "other";
}

/** A card's converted mana cost, capped at `MAX_COST`; lands, apart (`null`). */
export function handCost(c: HandCard): number | null {
	const i = c.origin?.info;
	if (!i || i.isLand) return null;
	const cmc = Math.round((i.cmcTenths ?? 0) / 10);
	return Math.min(MAX_COST, Math.max(0, cmc));
}

export type HandGroup =
	| { by: "type"; key: HandCardType; ids: CardId[] }
	| { by: "cost"; key: number | "lands"; ids: CardId[] };

/** The hand's groups (without the empty ones), in order. */
export function groupHand(cards: HandCard[], by: HandGrouping): HandGroup[] {
	if (by === "type") {
		const groups = new Map<HandCardType, CardId[]>();
		for (const c of cards) {
			const t = handCardType(c);
			groups.set(t, [...(groups.get(t) ?? []), c.id]);
		}
		return TYPES.flatMap((key) => {
			const ids = groups.get(key);
			return ids ? [{ by: "type" as const, key: key, ids }] : [];
		});
	}
	const lands: CardId[] = [];
	const costs = new Map<number, CardId[]>();
	for (const c of cards) {
		const cost = handCost(c);
		if (cost === null) lands.push(c.id);
		else costs.set(cost, [...(costs.get(cost) ?? []), c.id]);
	}
	const groups: HandGroup[] = [...costs.entries()]
		.sort((a, b) => a[0] - b[0])
		.map(([key, ids]) => ({ by: "cost" as const, key: key, ids }));
	return lands.length > 0 ? [{ by: "cost", key: "lands", ids: lands }, ...groups] : groups;
}

/**
 * **The opening hand in one row** (the mulligan with the phone sideways): the size
 * of each card so that `n` fit side by side in `width` × `height`, at its aspect
 * ratio (63 × 88) and without exceeding a width of `maximum` (the desktop one).
 */
export function cardInRow(
	width: number,
	height: number,
	n: number,
	gap = 6,
	maximum = 172,
): { w: number; h: number } {
	const k = Math.max(1, n);
	const byWidth = (width - (k - 1) * gap) / k;
	const byHeight = (height * 63) / 88;
	const w = Math.max(24, Math.floor(Math.min(byWidth, byHeight, maximum)));
	return { w, h: Math.floor((w * 88) / 63) };
}
