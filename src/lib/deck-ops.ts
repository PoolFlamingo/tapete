import type { DeckCard } from "@/bindings/DeckCard";

/**
 * Pure operations on a deck's card list. They touch nothing outside: they receive the list
 * and return another. The store uses them and the tests exercise them without mounting React
 * or Tauri.
 */

/** A new id for a copy (uuid v4). */
export function newId(): string {
	return crypto.randomUUID();
}

/** Moves the card from `from` to `target` (list indices). */
export function moveCard(cards: DeckCard[], from: number, target: number): DeckCard[] {
	if (from === target || from < 0 || from >= cards.length) return cards;
	const destination = Math.max(0, Math.min(target, cards.length - 1));
	const copy = cards.slice();
	const [c] = copy.splice(from, 1);
	copy.splice(destination, 0, c);
	return copy;
}

/** Moves a group of cards (by id) so that they start at `target`. */
export function moveGroup(cards: DeckCard[], ids: string[], target: number): DeckCard[] {
	const set = new Set(ids);
	const group = cards.filter((c) => set.has(c.id));
	if (group.length === 0) return cards;
	const rest = cards.filter((c) => !set.has(c.id));
	const pos = Math.max(0, Math.min(target, rest.length));
	return [...rest.slice(0, pos), ...group, ...rest.slice(pos)];
}

/** Duplicates the given cards, each copy right after its original. */
export function duplicateCards(
	cards: DeckCard[],
	ids: string[],
	id: () => string = newId,
): DeckCard[] {
	const set = new Set(ids);
	const out: DeckCard[] = [];
	for (const c of cards) {
		out.push(c);
		if (set.has(c.id)) out.push({ ...c, id: id(), locked: false });
	}
	return out;
}

export function removeEntries(cards: DeckCard[], ids: string[]): DeckCard[] {
	const set = new Set(ids);
	return cards.filter((c) => !set.has(c.id));
}

/** Inserts cards at a position (at the end if not given). */
export function insertCards(cards: DeckCard[], fresh: DeckCard[], en?: number): DeckCard[] {
	const pos = en === undefined ? cards.length : Math.max(0, Math.min(en, cards.length));
	return [...cards.slice(0, pos), ...fresh, ...cards.slice(pos)];
}

export function updateCards(
	cards: DeckCard[],
	ids: string[],
	change: (c: DeckCard) => DeckCard,
): DeckCard[] {
	const set = new Set(ids);
	return cards.map((c) => (set.has(c.id) ? change(c) : c));
}

/** `n` blank slots (what “+ Add page” adds). */
export function emptySlots(n: number, id: () => string = newId): DeckCard[] {
	return Array.from({ length: n }, () => ({
		id: id(),
		source: { kind: "blank" },
		front: null,
		back: { kind: "deckDefault" },
		edits: {
			rotation: "r0",
			crop: { zoom: 1, offsetX: 0, offsetY: 0 },
			adjust: {
				brightness: 0,
				exposure: 0,
				contrast: 0,
				saturation: 0,
				warmth: 0,
				vibrance: 0,
				sharpness: 0,
				clarity: 0,
				noiseReduction: 0,
				vignette: 0,
				fade: 0,
			},
		},
		locked: false,
		meta: {
			name: "",
			set: null,
			collectorNumber: null,
			lang: null,
			langFallback: false,
			layout: null,
			isDfc: false,
			imageStatus: null,
			highres: false,
			typeLine: null,
		},
	}));
}
