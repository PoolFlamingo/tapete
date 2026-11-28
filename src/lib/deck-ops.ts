import type { DeckCard } from "@/bindings/DeckCard";

/**
 * Operaciones puras sobre la lista de cartas de un deck. No tocan nada fuera:
 * reciben la lista y devuelven otra. El store las usa y los tests las prueban
 * sin montar React ni Tauri.
 */

/** Un id nuevo para una copia (uuid v4). */
export function newId(): string {
	return crypto.randomUUID();
}

/** Mueve la carta de `desde` a `hasta` (índices de la lista). */
export function moveCard(cards: DeckCard[], from: number, target: number): DeckCard[] {
	if (from === target || from < 0 || from >= cards.length) return cards;
	const destination = Math.max(0, Math.min(target, cards.length - 1));
	const copy = cards.slice();
	const [c] = copy.splice(from, 1);
	copy.splice(destination, 0, c);
	return copy;
}

/** Mueve un grupo de cartas (por id) para que empiecen en `hasta`. */
export function moveGroup(cards: DeckCard[], ids: string[], target: number): DeckCard[] {
	const set = new Set(ids);
	const group = cards.filter((c) => set.has(c.id));
	if (group.length === 0) return cards;
	const rest = cards.filter((c) => !set.has(c.id));
	const pos = Math.max(0, Math.min(target, rest.length));
	return [...rest.slice(0, pos), ...group, ...rest.slice(pos)];
}

/** Duplica las cartas indicadas, cada copia justo detrás de su original. */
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

/** Inserta cartas en una posición (al final si no se dice). */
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

/** `n` huecos en blanco (lo que añade «+ Añadir página»). */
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
