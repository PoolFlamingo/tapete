import type { CardEdits } from "@/bindings/CardEdits";
import type { DeckCard } from "@/bindings/DeckCard";

/**
 * **Which cards an edit reaches** in “Edit card”:
 * - `card`: only that one.
 * - `copies`: that one and its copies, those with the same image on the front (the same blob).
 *   Since the image is the same, everything is copied: rotation, framing and adjustments.
 * - `all`: that one in full and, on the rest of the cards with an image, only the color
 *   adjustments (one image's rotation and framing do not work for another).
 */
export type Scope = "card" | "copies" | "all";

/** The other cards in the deck with the same front image as `card`. */
export function copiesOf(cards: DeckCard[], card: DeckCard): DeckCard[] {
	const blob = card.front?.blob;
	if (!blob) return [];
	return cards.filter((c) => c.id !== card.id && c.front?.blob === blob);
}

/** The cards with the edit applied according to the scope. */
export function applyEdits(
	cards: DeckCard[],
	card: DeckCard,
	edits: CardEdits,
	scope: Scope,
): DeckCard[] {
	const blob = card.front?.blob;
	return cards.map((c) => {
		if (c.id === card.id) return { ...c, edits: edits };
		if (scope === "copies" && blob && c.front?.blob === blob) return { ...c, edits: edits };
		if (scope === "all" && c.front) return { ...c, edits: { ...c.edits, adjust: edits.adjust } };
		return c;
	});
}
