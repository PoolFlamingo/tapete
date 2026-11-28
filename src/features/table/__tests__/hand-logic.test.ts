import { describe, expect, it } from "vitest";
import { cardInRow, groupHand, handCardType, handCost, MAX_COST } from "../mobile/hand-logic";

type Info = {
	tipo: string | null;
	cmcDecimas: number | null;
	esTierra: boolean;
	esCriatura: boolean;
};

function card(id: number, i: Partial<Info>) {
	const info = { tipo: null, cmcDecimas: 0, esTierra: false, esCriatura: false, ...i };
	return { id, origen: { info } as never };
}

describe("the hand by type", () => {
	it("groups by type, in the usual order, and without empty groups", () => {
		const hand = [
			card(1, { tipo: "Instant", cmcDecimas: 20 }),
			card(2, { tipo: "Basic Land — Forest", esTierra: true }),
			card(3, { tipo: "Creature — Elf", esCriatura: true, cmcDecimas: 30 }),
			card(4, { tipo: "Sorcery", cmcDecimas: 40 }),
			card(5, { tipo: "Basic Land — Island", esTierra: true }),
		];
		const g = groupHand(hand, "tipo");
		expect(g.map((x) => [x.clave, x.ids])).toEqual([
			["tierra", [2, 5]],
			["criatura", [3]],
			["instantaneo", [1]],
			["conjuro", [4]],
		]);
	});

	it("an artifact creature is a creature; a double-faced one counts by its front face", () => {
		expect(handCardType(card(1, { tipo: "Artifact Creature — Golem", esCriatura: true }))).toBe(
			"criatura",
		);
		expect(handCardType(card(2, { tipo: "Enchantment // Land", esTierra: false }))).toBe(
			"encantamiento",
		);
		expect(handCardType(card(3, { tipo: "Planeswalker — Jace" }))).toBe("planeswalker");
		expect(handCardType(card(4, { tipo: "Battle — Siege" }))).toBe("batalla");
		expect(handCardType(card(5, { tipo: null }))).toBe("otro");
		expect(handCardType({ id: 6, origen: null })).toBe("otro");
	});
});

describe("the hand by cost", () => {
	it("lands first and then by cost, with a cap", () => {
		const hand = [
			card(1, { tipo: "Instant", cmcDecimas: 20 }),
			card(2, { tipo: "Land", esTierra: true }),
			card(3, { tipo: "Creature", esCriatura: true, cmcDecimas: 90 }),
			card(4, { tipo: "Artifact", cmcDecimas: 0 }),
			card(5, { tipo: "Sorcery", cmcDecimas: 20 }),
			card(6, { tipo: "Creature", esCriatura: true, cmcDecimas: 70 }),
		];
		const g = groupHand(hand, "coste");
		expect(g.map((x) => [x.clave, x.ids])).toEqual([
			["tierras", [2]],
			[0, [4]],
			[2, [1, 5]],
			[MAX_COST, [3, 6]],
		]);
	});

	it("the cost is rounded and lands have none", () => {
		expect(handCost(card(1, { cmcDecimas: 25 }))).toBe(3);
		expect(handCost(card(1, { esTierra: true }))).toBeNull();
		expect(handCost(card(1, { cmcDecimas: null }))).toBe(0);
	});

	it("an empty hand has no groups", () => {
		expect(groupHand([], "tipo")).toEqual([]);
		expect(groupHand([], "coste")).toEqual([]);
	});
});

describe("the opening hand in one row", () => {
	it("seven fit across a phone held sideways", () => {
		const { w, h } = cardInRow(857, 250, 7);
		expect(7 * w + 6 * 6).toBeLessThanOrEqual(857);
		expect(h).toBeLessThanOrEqual(250);
	});
	it("if height is what is lacking, the height rules", () => {
		const { w, h } = cardInRow(2000, 140, 7);
		expect(h).toBeLessThanOrEqual(140);
		expect(w).toBe(Math.floor((140 * 63) / 88));
	});
	it("never goes above the maximum or below 24", () => {
		expect(cardInRow(5000, 5000, 1).w).toBe(172);
		expect(cardInRow(10, 10, 7).w).toBe(24);
	});
});
