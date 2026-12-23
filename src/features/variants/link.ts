import type { CardSource } from "@/bindings/CardSource";
import type { CardSourceKind } from "@/bindings/CardSourceKind";
import type { DeckCard } from "@/bindings/DeckCard";
import type { ImagePrinting } from "@/bindings/ImagePrinting";
import {
	designIsItsImage,
	externalRefOf,
	ownDataOf,
	removeDesign,
	scryfallIdOf,
} from "@/features/design/groups";
import { call } from "@/lib/ipc";
import { useDeck } from "@/stores/deck-store";

/**
 * **Link a custom card with the real Scryfall card.** The image stays the custom one; what changes
 * is that the card “knows” what it is (name, set, type…) and counts in the statistics. It applies
 * to all copies with the same image.
 */

const isCustom = (c: DeckCard) => c.source.kind === "custom";

/** The card to link with: a Scryfall id or one from another source. */
export type LinkTarget = string | { id: string; source?: CardSourceKind | null };

/**
 * Does linking `c` with `destination` change its card? Then its design (made with the previous
 * one's data) is no longer valid.
 */
export function changesCard(c: DeckCard, destination: LinkTarget): boolean {
	const d = typeof destination === "string" ? { id: destination, source: null } : destination;
	return d.source ? externalRefOf(c) !== `${d.source}:${d.id}` : scryfallIdOf(c) !== d.id;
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
	imagePrinting?: ImagePrinting | null,
): Promise<string> {
	const d = typeof destination === "string" ? { id: destination, source: null } : destination;
	const meta = d.source
		? await call("card_link_external", { source: d.source, id: d.id })
		: await call("card_link", { scryfallId: d.id });
	const source: CardSource = d.source
		? { kind: "custom", external: { source: d.source, id: d.id } }
		: { kind: "custom", scryfallId: d.id };
	const deck = useDeck.getState().deck;
	const blob = deck?.cards.find((c) => c.id === id)?.front?.blob;
	// One written by hand is the same card, now with its official data: its design stays.
	const own = (deck?.cards ?? []).filter(
		(c) => ownDataOf(c) && (c.id === id || (blob && c.front?.blob === blob)),
	);
	const released = new Map(
		own.length > 0 && !d.source && deck
			? (
					await call("own_card_release", {
						cards: own,
						scryfallId: d.id,
						lang: deck.settings.designLang,
					})
				).map((c) => [c.id, c])
			: [],
	);
	useDeck.getState().setCards((cs) =>
		cs.map((c) =>
			isCustom(c) && (c.id === id || (blob && c.front?.blob === blob))
				? {
						...(released.get(c.id) ??
							(c.design && changesCard(c, destination) ? withoutDesign(c) : c)),
						ownData: undefined,
						source,
						// The image is custom: its status and language are not Scryfall's.
						meta: {
							...meta,
							imageStatus: null,
							highres: c.meta.highres,
							langFallback: false,
							imageLang: imageLanguage ?? c.meta.imageLang,
							imagePrinting: printingOfImage(c, destination, meta.name, imagePrinting),
						},
					}
				: c,
		),
	);
	return meta.name;
}

/** The card as it was before its design; if it had no other image, with the painted one. */
function withoutDesign(c: DeckCard): DeckCard {
	if (designIsItsImage(c)) return { ...c, design: undefined };
	return removeDesign([c], new Set([c.id]))[0];
}

/**
 * The printing the image shows (read in its footer), kept apart from the linked one, which is the
 * cheapest playable printing: only if it is the same card. Without a new reading, the one it had,
 * while the card does not change.
 */
function printingOfImage(
	c: DeckCard,
	destination: LinkTarget,
	name: string,
	read: ImagePrinting | null | undefined,
): string | undefined {
	const d = typeof destination === "string" ? { id: destination, source: null } : destination;
	if (d.source) return undefined;
	if (read) return read.name === name && read.id !== d.id ? read.id : undefined;
	return changesCard(c, destination) ? undefined : (c.meta.imagePrinting ?? undefined);
}

/** Removes the link (from this card and its copies with the same image). */
export function unlink(id: string) {
	const blob = useDeck.getState().deck?.cards.find((c) => c.id === id)?.front?.blob;
	useDeck
		.getState()
		.setCards((cs) =>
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
	c.source.kind === "custom" && (!!c.source.scryfallId || !!c.source.external);
