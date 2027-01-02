import type { CardId } from "@/bindings/CardId";
import type { CardView } from "@/bindings/CardView";
import { type BoardLayout, cardToPx } from "./board-layout";

/** The attached cards peek out at the top left of their card. */
export const PEEK = 0.22;

export type FieldSpot = { x: number; y: number; z?: number };

/**
 * **Where each battlefield card is painted**, in pixels (the center): those with
 * their own position, where the engine says, and the attached or stacked ones
 * (`adjuntaA`, `agrupadaBajo`) next to their card, peeking out at the top left.
 * The battlefield and dragging use it, so that what is attached moves with its
 * card with the same geometry. `children`: those of each card, in order.
 */
export function battlefieldSpots(
	ids: readonly CardId[],
	cards: Record<number, CardView | undefined>,
	layout: Pick<BoardLayout, "battlefield" | "card">,
): { placed: Map<CardId, FieldSpot>; children: Map<CardId, CardId[]> } {
	const { w, h } = layout.card;
	const spots = new Map<CardId, FieldSpot>();
	const childIds = hangingCards(ids, cards, (id) => !!cards[id]?.pos);
	for (const id of ids) {
		const c = cards[id];
		if (!c?.pos) continue;
		const parent = c.attachedTo ?? c.groupedUnder;
		if (parent !== null && cards[parent]?.pos) continue;
		const p = cardToPx(layout.battlefield, w, c.pos);
		spots.set(id, p);
		(childIds.get(id) ?? []).forEach((childId, i) => {
			const piled = cards[childId]?.attachedTo === null;
			const step = piled ? 4 : PEEK * w;
			spots.set(childId, {
				x: p.x - step * (i + 1),
				y: p.y - (piled ? 4 : PEEK * h) * (i + 1),
				z: Math.max(0, c.z - 1 - i),
			});
		});
	}
	return { placed: spots, children: childIds };
}

const parentOf = (c: CardView | undefined): CardId | null =>
	c?.attachedTo ?? c?.groupedUnder ?? null;

/**
 * What hangs from each card that is placed by itself, in order: what it carries, what is piled
 * under it and **what those carry** (the Equipment of a token in the middle of a pile), which
 * would otherwise be painted nowhere. `isThere`: whether a card can hold others.
 */
export function hangingCards(
	ids: readonly CardId[],
	cards: Record<number, CardView | undefined>,
	isThere: (id: CardId) => boolean,
): Map<CardId, CardId[]> {
	const direct = new Map<CardId, CardId[]>();
	for (const id of ids) {
		const parent = parentOf(cards[id]);
		if (parent !== null && isThere(parent)) direct.set(parent, [...(direct.get(parent) ?? []), id]);
	}
	const all = new Map<CardId, CardId[]>();
	for (const root of direct.keys()) {
		const seen = new Set([root]);
		const add = (id: CardId) => {
			for (const child of direct.get(id) ?? []) {
				if (seen.has(child)) continue;
				seen.add(child);
				add(child);
			}
		};
		add(root);
		seen.delete(root);
		all.set(root, [...seen]);
	}
	return all;
}

/** The card, placed by itself, next to which this one is painted; `null` if it hangs from none. */
export function cardItHangsFrom(
	c: CardView,
	cards: Record<number, CardView | undefined>,
): CardId | null {
	let parent = parentOf(c);
	for (let i = 0; i < 20 && parent !== null; i++) {
		const next = parentOf(cards[parent]);
		if (next === null) break;
		parent = next;
	}
	return parent;
}

/**
 * What goes along with `carried` when dragging them: their attached and stacked
 * cards (those already among the carried ones do not count).
 */
export function followers(carried: readonly CardId[], childIds: Map<CardId, CardId[]>): CardId[] {
	return carried.flatMap((id) => childIds.get(id) ?? []).filter((h) => !carried.includes(h));
}

/**
 * `ids` plus what hangs from them from someone else's battlefield (another
 * player's aura on my creature, my equipment on a creature someone else now
 * controls): it is painted next to its card, which is where it is, and not on
 * their battlefield.
 */
export function withOthersCards(
	ids: readonly CardId[],
	cards: Record<number, CardView | undefined>,
): CardId[] {
	const ownIds = new Set(ids);
	const others: CardId[] = [];
	for (const c of Object.values(cards)) {
		if (!c || ownIds.has(c.id) || c.zone.type !== "owned" || c.zone.zone !== "battlefield")
			continue;
		const parent = c.attachedTo ?? c.groupedUnder;
		if (parent !== null && ownIds.has(parent)) others.push(c.id);
	}
	return others.length === 0 ? [...ids] : [...ids, ...others];
}
