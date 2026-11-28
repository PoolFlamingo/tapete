import type { CardSummary } from "@/bindings/CardSummary";
import type { DeckCard } from "@/bindings/DeckCard";
import { call } from "@/lib/ipc";

/**
 * Brings a card from a search as a deck card: from Scryfall or, if it is from another source (a
 * Cockatrice token), from there (a custom card with its image and the link).
 */
export function fetchCard(c: Pick<CardSummary, "id" | "fuente">): Promise<DeckCard> {
	return c.fuente
		? call("card_fetch_external", { source: c.fuente, id: c.id })
		: call("card_fetch", { scryfallId: c.id });
}
