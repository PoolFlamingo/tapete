import type { CardSource } from "@/bindings/CardSource";
import type { CardSourceKind } from "@/bindings/CardSourceKind";
import type { DeckCard } from "@/bindings/DeckCard";
import { externalRefOf, removeDesign, scryfallIdOf } from "@/features/design/groups";
import { call } from "@/lib/ipc";
import { useDeck } from "@/stores/deck-store";

/**
 * **Link a custom card with the real Scryfall card.** The image stays the custom one; what changes
 * is that the card “knows” what it is (name, set, type…) and counts in the statistics. It applies
 * to all copies with the same image.
 */

const isCustom = (c: DeckCard) => c.source.kind === "custom";

/** The card to link with: a Scryfall id or one from another source. */
export type LinkTarget = string | { id: string; fuente?: CardSourceKind | null };

/**
 * Does linking `c` with `destination` change its card? Then its design (made with the previous
 * one's data) is no longer valid.
 */
export function changesCard(c: DeckCard, destination: LinkTarget): boolean {
	const d = typeof destination === "string" ? { id: destination, fuente: null } : destination;
	return d.fuente ? externalRefOf(c) !== `${d.fuente}:${d.id}` : scryfallIdOf(c) !== d.id;
}

/**
 * Links card `id` (and the copies with the same image) with `destination`: a Scryfall id or a card
 * from another source (a Cockatrice token). `imageLanguage`: the image language if known (the
 * footer read by OCR); otherwise it keeps the one it had. A card with another card's design loses
 * it (goes back to how it was before being designed, with the new link): otherwise the editor would
 * keep showing the previous card's design, and “Remove design” would give it back the old link.
 */
export async function link(
	id: string,
	destination: LinkTarget,
	imageLanguage?: string | null,
): Promise<string> {
	const d = typeof destination === "string" ? { id: destination, fuente: null } : destination;
	const meta = d.fuente
		? await call("card_link_external", { source: d.fuente, id: d.id })
		: await call("card_link", { scryfallId: d.id });
	const source: CardSource = d.fuente
		? { kind: "custom", externa: { fuente: d.fuente, id: d.id } }
		: { kind: "custom", scryfallId: d.id };
	const blob = useDeck.getState().deck?.cards.find((c) => c.id === id)?.front?.blob;
	useDeck.getState().setCartas((cs) =>
		cs.map((c) =>
			isCustom(c) && (c.id === id || (blob && c.front?.blob === blob))
				? {
						...(c.design && changesCard(c, destination)
							? removeDesign([c], new Set([c.id]))[0]
							: c),
						source,
						// The image is custom: its status and language are not Scryfall's.
						meta: {
							...meta,
							imageStatus: null,
							highres: c.meta.highres,
							langFallback: false,
							imageLang: imageLanguage ?? c.meta.imageLang,
						},
					}
				: c,
		),
	);
	return meta.name;
}

/** Removes the link (from this card and its copies with the same image). */
export function unlink(id: string) {
	const blob = useDeck.getState().deck?.cards.find((c) => c.id === id)?.front?.blob;
	useDeck
		.getState()
		.setCartas((cs) =>
			cs.map((c) =>
				isCustom(c) && (c.id === id || (blob && c.front?.blob === blob))
					? { ...c, source: { kind: "custom" } }
					: c,
			),
		);
}

/** One custom card per image (copies go together), from among `ids` or from the whole deck. */
export function customCardsByImage(ids?: string[]): DeckCard[] {
	const filter = ids ? new Set(ids) : null;
	const byImage = new Map<string, DeckCard>();
	for (const c of useDeck.getState().deck?.cards ?? []) {
		if (filter && !filter.has(c.id)) continue;
		if (isCustom(c) && c.front && !byImage.has(c.front.blob)) byImage.set(c.front.blob, c);
	}
	return [...byImage.values()];
}

export const isLinked = (c: DeckCard) =>
	c.source.kind === "custom" && (!!c.source.scryfallId || !!c.source.externa);
