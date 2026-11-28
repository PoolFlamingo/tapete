import type { CardId } from "@/bindings/CardId";
import type { CardView } from "@/bindings/CardView";

/**
 * **The whole hand on mobile**, grouped by type or by cost. It only distributes
 * the cards the hand already has (the order within each group is the hand's);
 * what can be done with them is still up to the engine.
 */

export type HandGrouping = "tipo" | "coste";

/** The groups by type, in the order they are shown. */
export const TYPES = [
	"tierra",
	"criatura",
	"planeswalker",
	"instantaneo",
	"conjuro",
	"artefacto",
	"encantamiento",
	"batalla",
	"otro",
] as const;
export type HandCardType = (typeof TYPES)[number];

/** From this mana value, they all go to the same group ("7 or more"). */
export const MAX_COST = 7;

type HandCard = Pick<CardView, "id" | "origen">;

/** A card's group by type: the first that fits (an artifact creature is a creature). */
export function handCardType(c: HandCard): HandCardType {
	const i = c.origen?.info;
	if (!i) return "otro";
	// Of a double-faced card the front one counts.
	const t = (i.tipo ?? "").toLowerCase().split(" // ")[0] ?? "";
	if (i.esTierra) return "tierra";
	if (i.esCriatura) return "criatura";
	if (t.includes("planeswalker")) return "planeswalker";
	if (t.includes("instant")) return "instantaneo";
	if (t.includes("sorcery")) return "conjuro";
	if (t.includes("artifact")) return "artefacto";
	if (t.includes("enchantment")) return "encantamiento";
	if (t.includes("battle")) return "batalla";
	return "otro";
}

/** A card's converted mana cost, capped at `MAX_COST`; lands, apart (`null`). */
export function handCost(c: HandCard): number | null {
	const i = c.origen?.info;
	if (!i || i.esTierra) return null;
	const cmc = Math.round((i.cmcDecimas ?? 0) / 10);
	return Math.min(MAX_COST, Math.max(0, cmc));
}

export type HandGroup =
	| { por: "tipo"; clave: HandCardType; ids: CardId[] }
	| { por: "coste"; clave: number | "tierras"; ids: CardId[] };

/** The hand's groups (without the empty ones), in order. */
export function groupHand(cards: HandCard[], by: HandGrouping): HandGroup[] {
	if (by === "tipo") {
		const groups = new Map<HandCardType, CardId[]>();
		for (const c of cards) {
			const t = handCardType(c);
			groups.set(t, [...(groups.get(t) ?? []), c.id]);
		}
		return TYPES.flatMap((key) => {
			const ids = groups.get(key);
			return ids ? [{ por: "tipo" as const, clave: key, ids }] : [];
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
		.map(([key, ids]) => ({ por: "coste" as const, clave: key, ids }));
	return lands.length > 0 ? [{ por: "coste", clave: "tierras", ids: lands }, ...groups] : groups;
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
