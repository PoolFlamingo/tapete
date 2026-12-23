import type { BeforeDesign } from "@/bindings/BeforeDesign";
import type { CardDesign } from "@/bindings/CardDesign";
import type { DeckCard } from "@/bindings/DeckCard";
import { duplicateCards } from "@/lib/deck-ops";

/**
 * The deck cards grouped the way they are designed: all copies of the same Scryfall card (or the
 * same Cockatrice token) together (a design applies to all of them, except with “only this copy”).
 * Those written by hand go by their name. The other unlinked ones stay on their own and cannot be
 * designed.
 */
export type CardGroup = {
	key: string;
	/** The Scryfall card (`null` = custom card, unlinked or linked to another source). */
	scryfallId: string | null;
	/** Linked to a card (from Scryfall or another source) or written by hand: it can be designed. */
	linked: boolean;
	cards: DeckCard[];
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
	if (c.source.kind !== "custom" || c.source.scryfallId || !c.source.external) return null;
	return `${c.source.external.source}:${c.source.external.id}`;
}

/** Linked to nothing: only then can the person say which card it is (`ownData`). */
export const isUnlinked = (c: DeckCard) =>
	c.source.kind === "custom" && !c.source.scryfallId && !c.source.external;

/** The data written by hand of an experimental card (`null`: it has none, or it is linked). */
export const ownDataOf = (c: DeckCard) => (isUnlinked(c) ? (c.ownData ?? null) : null);

/** Which experimental card it is: its copies are the ones with the same name. */
export function ownKeyOf(c: DeckCard): string | null {
	const d = ownDataOf(c);
	return d ? d.faces.map((f) => f.name.toLowerCase()).join(" // ") : null;
}

/** Can it be designed? Linked to a card from Scryfall or from another source, or written by hand. */
export const designable = (c: DeckCard) =>
	scryfallIdOf(c) !== null || externalRefOf(c) !== null || ownDataOf(c) !== null;

export function groupCards(cards: DeckCard[]): CardGroup[] {
	const groups = new Map<string, CardGroup>();
	for (const c of cards) {
		if (c.source.kind === "blank") continue;
		const id = scryfallIdOf(c);
		const external = id ? null : externalRefOf(c);
		const own = ownKeyOf(c);
		const key = id
			? `s:${id}`
			: external
				? `e:${external}`
				: own !== null
					? `o:${own}`
					: `c:${c.id}`;
		const g = groups.get(key);
		if (g) g.cards.push(c);
		else groups.set(key, { key: key, scryfallId: id, linked: designable(c), cards: [c] });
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
		? eligible.flatMap((g) => g.cards.map((c) => c.id))
		: eligible.flatMap((g) => (g.cards[0] ? [g.cards[0].id] : []));
	if (ids.length === 0) return null;
	const i = byCopies
		? ids.indexOf(current ?? "")
		: eligible.findIndex((g) => g.cards.some((c) => c.id === current));
	if (i < 0) return (dir > 0 ? ids[0] : ids[ids.length - 1]) ?? null;
	return ids[(i + dir + ids.length) % ids.length] ?? null;
}

/** The design state of a group (that of its first copy). */
export type DesignState = "unlinked" | "undesigned" | "draft" | "ready";

export function stateOf(g: CardGroup): DesignState {
	if (!g.linked) return "unlinked";
	const d = g.cards[0]?.design;
	if (!d) return "undesigned";
	return d.status === "ready" ? "ready" : "draft";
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
	const ids = new Set(all ? group.cards.map((c) => c.id) : [main]);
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
		c.id === replacement ? { ...c, mark: "variant" as const } : c,
	);
}

/** Whether the design is the only image of the card: an experimental one made from nothing. */
export const designIsItsImage = (c: DeckCard) =>
	!!c.design && !c.design.before.front && ownDataOf(c) !== null;

/** Leaves the cards as they were before the design (one that has no other image keeps it). */
export function removeDesign(cards: DeckCard[], ids: Set<string>): DeckCard[] {
	return cards.map((c) => {
		if (!ids.has(c.id) || !c.design || designIsItsImage(c)) return c;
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
