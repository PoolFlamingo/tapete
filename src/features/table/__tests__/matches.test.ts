import { describe, expect, it } from "vitest";
import type { MatchView } from "@/bindings/MatchView";
import { offersDeckChange, requiresList } from "../matches";

const view = (deckChange: boolean, finished: boolean | null): MatchView => ({
	deckChange,
	state:
		finished === null
			? undefined
			: { bestOf: 3, score: [1, 0], plays: 1, needed: 2, finished, winners: [] },
});

describe("offersDeckChange", () => {
	it("only if the game allows it", () => {
		expect(offersDeckChange(view(false, null))).toBe(false);
		expect(offersDeckChange(view(true, null))).toBe(true);
		expect(offersDeckChange(null)).toBe(false);
	});
	it("not when the match is decided: there is no next game", () => {
		expect(offersDeckChange(view(true, false))).toBe(true);
		expect(offersDeckChange(view(true, true))).toBe(false);
	});
});

describe("requiresList", () => {
	it("Commander with more than 100 cards asks for a list", () => {
		expect(requiresList("commander", 101)).toBe(true);
		expect(requiresList("commander", 100)).toBe(false);
		expect(requiresList("constructed", 140)).toBe(false);
	});
});
