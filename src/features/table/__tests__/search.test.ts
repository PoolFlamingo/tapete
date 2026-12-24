import { describe, expect, it } from "vitest";
import type { CardView } from "@/bindings/CardView";
import { filterCards, topAfterTaking } from "../dialogs/search";

function card(id: number, name: string, kind: string, colors: string[]): CardView {
	return {
		id,
		origin: {
			deckCard: "",
			name: name,
			faces: [],
			back: { kind: "generic" },
			scryfallId: null,
			info: {
				kind: kind,
				cmcTenths: 0,
				cost: null,
				colors: colors,
				isLand: kind.includes("Land"),
				isCreature: kind.includes("Creature"),
				isLegendary: false,
				power: null,
				toughness: null,
				loyalty: null,
				keywords: [],
				roles: [],
				flatBonus: null,
				isCommander: false,
			},
		},
	} as unknown as CardView;
}

const cards = [
	card(1, "Forest", "Basic Land — Forest", []),
	card(2, "Llanowar Elves", "Creature — Elf Druid", ["G"]),
	card(3, "Lightning Bolt", "Instant", ["R"]),
	card(4, "Sol Ring", "Artifact", []),
];

describe("library search", () => {
	it("by name or type, ignoring case", () => {
		expect(filterCards(cards, { text: "bolt", kind: "all", color: "" }).map((c) => c.id)).toEqual([
			3,
		]);
		expect(filterCards(cards, { text: "elf", kind: "all", color: "" }).map((c) => c.id)).toEqual([
			2,
		]);
	});
	it("by type and color", () => {
		expect(filterCards(cards, { text: "", kind: "land", color: "" }).map((c) => c.id)).toEqual([1]);
		expect(filterCards(cards, { text: "", kind: "nonland", color: "" }).map((c) => c.id)).toEqual([
			2, 3, 4,
		]);
		expect(filterCards(cards, { text: "", kind: "all", color: "G" }).map((c) => c.id)).toEqual([2]);
		expect(filterCards(cards, { text: "", kind: "all", color: "C" }).map((c) => c.id)).toEqual([
			1, 4,
		]);
	});
	it("unknown face-down cards do not show up", () => {
		const hidden = { ...cards[0], origin: null } as unknown as CardView;
		expect(filterCards([hidden], { text: "", kind: "all", color: "" })).toEqual([]);
	});
});

describe("topAfterTaking", () => {
	it("what is put on top is noted in order and the last one ends up on the very top", () => {
		let a = topAfterTaking([], 4, "top");
		a = topAfterTaking(a, 9, "top");
		expect(a).toEqual([4, 9]);
	});

	it("putting it on top again leaves it last, without repeating it", () => {
		expect(topAfterTaking([4, 9], 4, "top")).toEqual([9, 4]);
	});

	it("what is sent to another zone, or to the bottom, is no longer put back on top", () => {
		expect(topAfterTaking([4, 9], 4, "bottom")).toEqual([9]);
		expect(topAfterTaking([4, 9], 4, "exile")).toEqual([9]);
		expect(topAfterTaking([4, 9], 4, "hand")).toEqual([9]);
		expect(topAfterTaking([4, 9], 7, "graveyard")).toEqual([4, 9]);
	});
});
