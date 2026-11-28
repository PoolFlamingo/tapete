import { describe, expect, it } from "vitest";
import { cardInRow, groupHand, handCardType, handCost, MAX_COST } from "../mobile/hand-logic";

type Info = {
	kind: string | null;
	cmcTenths: number | null;
	isLand: boolean;
	isCreature: boolean;
};

function card(id: number, i: Partial<Info>) {
	const info = { kind: null, cmcTenths: 0, isLand: false, isCreature: false, ...i };
	return { id, origin: { info } as never };
}

describe("the hand by type", () => {
	it("groups by type, in the usual order, and without empty groups", () => {
		const hand = [
			card(1, { kind: "Instant", cmcTenths: 20 }),
			card(2, { kind: "Basic Land — Forest", isLand: true }),
			card(3, { kind: "Creature — Elf", isCreature: true, cmcTenths: 30 }),
			card(4, { kind: "Sorcery", cmcTenths: 40 }),
			card(5, { kind: "Basic Land — Island", isLand: true }),
		];
		const g = groupHand(hand, "tipo");
		expect(g.map((x) => [x.key, x.ids])).toEqual([
			["tierra", [2, 5]],
			["criatura", [3]],
			["instantaneo", [1]],
			["conjuro", [4]],
		]);
	});

	it("an artifact creature is a creature; a double-faced one counts by its front face", () => {
		expect(handCardType(card(1, { kind: "Artifact Creature — Golem", isCreature: true }))).toBe(
			"criatura",
		);
		expect(handCardType(card(2, { kind: "Enchantment // Land", isLand: false }))).toBe(
			"encantamiento",
		);
		expect(handCardType(card(3, { kind: "Planeswalker — Jace" }))).toBe("planeswalker");
		expect(handCardType(card(4, { kind: "Battle — Siege" }))).toBe("batalla");
		expect(handCardType(card(5, { kind: null }))).toBe("otro");
		expect(handCardType({ id: 6, origin: null })).toBe("otro");
	});
});

describe("the hand by cost", () => {
	it("lands first and then by cost, with a cap", () => {
		const hand = [
			card(1, { kind: "Instant", cmcTenths: 20 }),
			card(2, { kind: "Land", isLand: true }),
			card(3, { kind: "Creature", isCreature: true, cmcTenths: 90 }),
			card(4, { kind: "Artifact", cmcTenths: 0 }),
			card(5, { kind: "Sorcery", cmcTenths: 20 }),
			card(6, { kind: "Creature", isCreature: true, cmcTenths: 70 }),
		];
		const g = groupHand(hand, "coste");
		expect(g.map((x) => [x.key, x.ids])).toEqual([
			["tierras", [2]],
			[0, [4]],
			[2, [1, 5]],
			[MAX_COST, [3, 6]],
		]);
	});

	it("the cost is rounded and lands have none", () => {
		expect(handCost(card(1, { cmcTenths: 25 }))).toBe(3);
		expect(handCost(card(1, { isLand: true }))).toBeNull();
		expect(handCost(card(1, { cmcTenths: null }))).toBe(0);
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
