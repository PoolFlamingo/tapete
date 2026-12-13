import { describe, expect, it } from "vitest";
import { dropInHand, slotAt, sortHand } from "../hand-order";

const card = (id: number, name: string, kind: string, cmc: number, colors: string[] = []) => ({
	id,
	origin: {
		name,
		info: {
			kind,
			cmcTenths: cmc * 10,
			colors,
			isLand: kind.includes("Land"),
			isCreature: kind.includes("Creature"),
		},
	},
});

const cards = {
	1: card(1, "Shock", "Instant", 1, ["R"]),
	2: card(2, "Forest", "Basic Land — Forest", 0),
	3: card(3, "Bear", "Creature — Bear", 2, ["G"]),
	4: card(4, "Angel", "Creature — Angel", 5, ["W"]),
	5: card(5, "Signet", "Artifact", 2),
} as never;

const hand = [1, 2, 3, 4, 5];

describe("the order of one's own hand", () => {
	it("by mana value, lands first", () => {
		expect(sortHand(hand, cards, "cost", undefined)).toEqual([2, 1, 3, 5, 4]);
	});
	it("by type, as the mobile hand groups it", () => {
		expect(sortHand(hand, cards, "type", undefined)).toEqual([2, 3, 4, 1, 5]);
	});
	it("by colour: white, blue, black, red, green, colourless and lands", () => {
		expect(sortHand(hand, cards, "colour", undefined)).toEqual([4, 1, 3, 5, 2]);
	});
	it("by name", () => {
		expect(sortHand(hand, cards, "name", undefined)).toEqual([4, 3, 2, 1, 5]);
	});
	it("by hand, what is new goes at the end in the engine's order", () => {
		expect(sortHand(hand, cards, "manual", [4, 1])).toEqual([4, 1, 2, 3, 5]);
		expect(sortHand(hand, cards, "manual", undefined)).toEqual(hand);
		// What is no longer in the hand does not count.
		expect(sortHand([1, 2], cards, "manual", [9, 2])).toEqual([2, 1]);
	});
	it("a card dropped falls before the first centre to its right", () => {
		const centres = [10, 20, 30];
		expect(slotAt(centres, 5)).toBe(0);
		expect(slotAt(centres, 25)).toBe(2);
		expect(slotAt(centres, 99)).toBe(3);
		expect(dropInHand([1, 2, 3, 4], [4], 1)).toEqual([1, 4, 2, 3]);
		expect(dropInHand([1, 2, 3, 4], [1, 2], 9)).toEqual([3, 4, 1, 2]);
	});
});
