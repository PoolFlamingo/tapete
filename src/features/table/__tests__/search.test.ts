import { describe, expect, it } from "vitest";
import type { CardView } from "@/bindings/CardView";
import { filterCards, topAfterTaking } from "../dialogs/search";

function card(id: number, name: string, kind: string, colors: string[]): CardView {
	return {
		id,
		origin: {
			cartaDeck: "",
			name: name,
			faces: [],
			back: { kind: "generica" },
			scryfallId: null,
			info: {
				kind: kind,
				cmcDecimas: 0,
				coste: null,
				colors: colors,
				isLand: kind.includes("Land"),
				isCreature: kind.includes("Creature"),
				esLegendaria: false,
				power: null,
				resistencia: null,
				lealtad: null,
				palabrasClave: [],
				funciones: [],
				bonoFijo: null,
				esComandante: false,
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
		expect(filterCards(cards, { text: "bolt", kind: "todo", color: "" }).map((c) => c.id)).toEqual([
			3,
		]);
		expect(filterCards(cards, { text: "elf", kind: "todo", color: "" }).map((c) => c.id)).toEqual([
			2,
		]);
	});
	it("by type and color", () => {
		expect(filterCards(cards, { text: "", kind: "tierra", color: "" }).map((c) => c.id)).toEqual([
			1,
		]);
		expect(filterCards(cards, { text: "", kind: "noTierra", color: "" }).map((c) => c.id)).toEqual([
			2, 3, 4,
		]);
		expect(filterCards(cards, { text: "", kind: "todo", color: "G" }).map((c) => c.id)).toEqual([
			2,
		]);
		expect(filterCards(cards, { text: "", kind: "todo", color: "C" }).map((c) => c.id)).toEqual([
			1, 4,
		]);
	});
	it("unknown face-down cards do not show up", () => {
		const hidden = { ...cards[0], origin: null } as unknown as CardView;
		expect(filterCards([hidden], { text: "", kind: "todo", color: "" })).toEqual([]);
	});
});

describe("topAfterTaking", () => {
	it("what is put on top is noted in order and the last one ends up on the very top", () => {
		let a = topAfterTaking([], 4, "library");
		a = topAfterTaking(a, 9, "library");
		expect(a).toEqual([4, 9]);
	});

	it("putting it on top again leaves it last, without repeating it", () => {
		expect(topAfterTaking([4, 9], 4, "library")).toEqual([9, 4]);
	});

	it("what is sent to another zone is no longer put back on top", () => {
		expect(topAfterTaking([4, 9], 4, "hand")).toEqual([9]);
		expect(topAfterTaking([4, 9], 7, "graveyard")).toEqual([4, 9]);
	});
});
