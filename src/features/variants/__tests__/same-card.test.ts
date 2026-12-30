import { describe, expect, it } from "vitest";
import type { DeckCard } from "@/bindings/DeckCard";
import { isSameCard } from "../variant-dialog";

const card = (name: string, kind: "scryfall" | "token", scryfallId: string) =>
	({ meta: { name }, source: { kind, scryfallId } }) as unknown as DeckCard;

describe("isSameCard", () => {
	it("a card is the same on any printing", () => {
		expect(isSameCard(card("Forest", "scryfall", "a"), card("Forest", "scryfall", "b"))).toBe(true);
		expect(isSameCard(card("Forest", "scryfall", "a"), card("Island", "scryfall", "a"))).toBe(
			false,
		);
	});
	it("two different tokens called the same are not", () => {
		const flying = card("Spirit", "token", "1-1-flying");
		expect(isSameCard(card("Spirit", "token", "4-5"), flying)).toBe(false);
		expect(isSameCard(card("Spirit", "token", "1-1-flying"), flying)).toBe(true);
	});
});
