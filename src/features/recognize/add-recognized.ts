/** Putting into the deck what was recognized (from the dialog or from the live scanner). */
import type { DeckCard } from "@/bindings/DeckCard";
import type { T } from "@/features/decklist/actions";
import { fetchCard } from "@/features/variants/fetch-card";
import { insertCards, newId, removeEntries } from "@/lib/deck-ops";
import { useDeck } from "@/stores/deck-store";
import type { RecognizeMode } from "@/stores/recognize-store";
import { useUi } from "@/stores/ui-store";
import { itemsToAdd, type RecognizedItem } from "./logic";

/**
 * Adds each chosen card with its copies, like “Add card”: at the position it was opened from and,
 * if opened from a blank slot, in its place. Returns how many copies went in.
 */
export async function addToDeck(
	items: RecognizedItem[],
	mode: RecognizeMode,
	t: T,
): Promise<number> {
	const fresh: DeckCard[] = [];
	for (const { carta: card, cantidad: quantity } of itemsToAdd(items)) {
		const base = await fetchCard(card);
		for (let i = 0; i < quantity; i++) fresh.push(i === 0 ? base : { ...base, id: newId() });
	}
	if (fresh.length === 0) return 0;
	const en = mode.tipo === "deck" ? mode.en : undefined;
	const slot = mode.tipo === "deck" ? mode.hueco : undefined;
	useDeck
		.getState()
		.setCartas((cs) => insertCards(slot ? removeEntries(cs, [slot]) : cs, fresh, en));
	useUi.getState().anunciar(t("{n} cards added to the deck", { n: fresh.length }));
	return fresh.length;
}
