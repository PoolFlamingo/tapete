import type { Deck } from "@/bindings/Deck";
import { resolveDecklist, type T } from "@/features/decklist/actions";
import { call } from "@/lib/ipc";
import { saveNow } from "@/stores/deck-store";
import type { SampleDeck } from "./sample-decks";
import { useLibrary } from "./store";

/**
 * Adds a sample deck to the library: it creates it with its name, resolves its list with Scryfall
 * like “Load list” and saves it. It does not touch the deck that is open. Returns the new deck and
 * what was not found (the lists are checked, so it should be empty), or `null` if it was cancelled.
 */
export async function addSampleDeck(
	sample: SampleDeck,
	name: string,
	t: T,
): Promise<{ deck: Deck; missing: string[] } | null> {
	await saveNow();
	const list = await call("parse_decklist", { text: sample.list });
	const resolved = await resolveDecklist(list, t);
	if (!resolved) return null;
	const created = await call("deck_create", { name });
	const deck: Deck = { ...created, decklistText: sample.list, cards: resolved.cards };
	await call("deck_save", { deck });
	await useLibrary.getState().refresh();
	return { deck, missing: resolved.unresolved.map((u) => u.name) };
}
