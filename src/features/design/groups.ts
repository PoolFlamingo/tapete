import type { BeforeDesign } from "@/bindings/BeforeDesign";
import type { CardDesign } from "@/bindings/CardDesign";
import type { DeckCard } from "@/bindings/DeckCard";
import { duplicateCards } from "@/lib/deck-ops";

/**
 * The deck cards grouped the way they are designed: all copies of the same Scryfall card (or the
 * same Cockatrice token) together (a design applies to all of them, except with “only this copy”).
 * Unlinked custom ones stay on their own and cannot be designed.
 */
export type CardGroup = {
	clave: string;
	/** The Scryfall card (`null` = custom card, unlinked or linked to another source). */
	scryfallId: string | null;
	/** Linked to a card (from Scryfall or another source): it can be designed. */
	vinculada: boolean;
	cartas: DeckCard[];
};

export function scryfallIdOf(c: DeckCard): string | null {
	switch (c.source.kind) {
		case "scryfall":
		case "token":
			return c.source.scryfallId;
		case "custom":
			return c.source.scryfallId ?? null;
		default:
			return null;
	}
}

/**
 * The card from another source (`cockatrice:<id>`) of a custom card linked to a token Scryfall does
 * not have.
 */
export function externalRefOf(c: DeckCard): string | null {
	if (c.source.kind !== "custom" || c.source.scryfallId || !c.source.externa) return null;
	return `${c.source.externa.fuente}:${c.source.externa.id}`;
}

/** Can it be designed? Linked to a card from Scryfall or from another source. */
export const designable = (c: DeckCard) => scryfallIdOf(c) !== null || externalRefOf(c) !== null;

export function groupCards(cards: DeckCard[]): CardGroup[] {
	const groups = new Map<string, CardGroup>();
	for (const c of cards) {
		if (c.source.kind === "blank") continue;
		const id = scryfallIdOf(c);
		const external = id ? null : externalRefOf(c);
		const key = id ? `s:${id}` : external ? `e:${external}` : `c:${c.id}`;
		const g = groups.get(key);
		if (g) g.cartas.push(c);
		else
			groups.set(key, { clave: key, scryfallId: id, vinculada: !!(id || external), cartas: [c] });
	}
	return [...groups.values()];
}

/**
 * The card the arrows move to from `current` (the copy being designed): the first one of the next
 * card or, with `byCopies`, the next copy even if it is of the same card. Wraps around at the end.
 */
export function neighbor(
	eligible: CardGroup[],
	current: string | null,
	dir: 1 | -1,
	byCopies: boolean,
): string | null {
	const ids = byCopies
		? eligible.flatMap((g) => g.cartas.map((c) => c.id))
		: eligible.flatMap((g) => (g.cartas[0] ? [g.cartas[0].id] : []));
	if (ids.length === 0) return null;
	const i = byCopies
		? ids.indexOf(current ?? "")
		: eligible.findIndex((g) => g.cartas.some((c) => c.id === current));
	if (i < 0) return (dir > 0 ? ids[0] : ids[ids.length - 1]) ?? null;
	return ids[(i + dir + ids.length) % ids.length] ?? null;
}

/** The design state of a group (that of its first copy). */
export type DesignState = "sinVincular" | "sinDiseno" | "borrador" | "listo";

export function stateOf(g: CardGroup): DesignState {
	if (!g.vinculada) return "sinVincular";
	const d = g.cartas[0]?.design;
	if (!d) return "sinDiseno";
	return d.status === "ready" ? "listo" : "borrador";
}

/** How a card was before being designed (for “Remove design”). */
export function beforeDesignOf(c: DeckCard): BeforeDesign {
	return (
		c.design?.before ?? {
			source: c.source,
			front: c.front ?? undefined,
			back: c.back,
			edits: c.edits,
		}
	);
}

/** The collection numbers already in the deck (to number the next one). */
export function usedNumbers(cards: DeckCard[]): string[] {
	const v: string[] = [];
	for (const c of cards) if (c.design?.footer.number) v.push(c.design.footer.number);
	return v;
}

/**
 * Puts the saved card (`created`, returned by Rust with its thumbnail) into the deck: in `main`
 * and, if `all`, in the other copies of the group, each with its own “before”.
 */
export function applyToDeck(
	cards: DeckCard[],
	group: CardGroup,
	main: string,
	created: DeckCard,
	all: boolean,
): DeckCard[] {
	const ids = new Set(all ? group.cartas.map((c) => c.id) : [main]);
	return cards.map((c) => {
		if (!ids.has(c.id)) return c;
		if (c.id === main) return created;
		const design: CardDesign | undefined = created.design
			? { ...created.design, before: beforeDesignOf(c) }
			: undefined;
		return { ...created, id: c.id, locked: c.locked, design };
	});
}

/**
 * Another copy of card `id`, right after it and with a copy of its design, marked as a design
 * variant (it prints, but does not count towards the deck). If `id` is not there, the cards do not
 * change.
 */
export function withVariant(cards: DeckCard[], id: string, replacement: string): DeckCard[] {
	return duplicateCards(cards, [id], () => replacement).map((c) =>
		c.id === replacement ? { ...c, marca: "variante" as const } : c,
	);
}

/** Leaves the cards as they were before the design. */
export function removeDesign(cards: DeckCard[], ids: Set<string>): DeckCard[] {
	return cards.map((c) => {
		if (!ids.has(c.id) || !c.design) return c;
		const a = c.design.before;
		const { design: _removed, ...rest } = c;
		return {
			...rest,
			source: a.source,
			front: a.front ?? null,
			back: a.back,
			edits: a.edits,
		};
	});
}
