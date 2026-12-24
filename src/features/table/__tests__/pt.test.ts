import { describe, expect, it } from "vitest";
import type { CardView } from "@/bindings/CardView";
import { counterBonus, ptOf, sharedPtRow } from "../pt";

function card(power: string | null, changes: Partial<CardView> = {}): CardView {
	return {
		id: 1,
		zone: { type: "owned", player: 0, zone: "battlefield" },
		owner: 0,
		controller: 0,
		origin: {
			deckCard: "",
			name: "Oso",
			faces: [],
			back: { type: "generic" },
			scryfallId: null,
			info: {
				kind: "Creature",
				cmcTenths: 20,
				cost: null,
				colors: [],
				isLand: false,
				isCreature: true,
				isLegendary: false,
				power: power,
				toughness: power,
				loyalty: null,
				keywords: [],
				roles: [],
				flatBonus: null,
				isCommander: false,
			},
		},
		back: { type: "generic" },
		face: 0,
		tapped: false,
		faceDown: false,
		phasedOut: false,
		doesNotUntap: false,
		counters: {},
		keywords: [],
		labels: [],
		pt: { others: [0, 0], untilEndOfTurn: [0, 0], fixed: null },
		attachedTo: null,
		returnTo: null,
		pos: null,
		z: 0,
		highlighted: null,
		isToken: false,
		copyOf: null,
		amount: 1,
		groupedUnder: null,
		enteredRound: 0,
		ability: null,
		beingViewed: false,
		revealed: false,
		...changes,
	};
}

describe("power and toughness counters", () => {
	it("adds any +X/+Y by its amount and skips the others", () => {
		expect(counterBonus({ "+2/+2": 2, "-0/-1": 3, "+1/+0": 1, oil: 4 })).toEqual([5, 1]);
		expect(counterBonus({ "-1/-1": 1 })).toEqual([-1, -1]);
		expect(counterBonus({ "-0/-0": 2, stun: 1 })).toEqual([0, 0]);
	});
	it("ptOf uses them", () => {
		expect(ptOf(card("1", { counters: { "+2/+2": 1, "+0/+1": 2 } }))).toEqual({
			f: 3,
			r: 5,
			changed: true,
		});
	});
});

describe("power and toughness", () => {
	it("the printed one, unchanged", () => {
		expect(ptOf(card("2"))).toEqual({ f: 2, r: 2, changed: false });
		expect(ptOf(card(null))).toBeNull();
	});
	it("counters and rows add up; the fixed one overrides", () => {
		const c = card("2", {
			counters: { "+1/+1": 3, "-1/-1": 1 },
			pt: { others: [1, 0], untilEndOfTurn: [0, 2], fixed: null },
		});
		expect(ptOf(c)).toEqual({ f: 5, r: 6, changed: true });
		expect(ptOf({ ...c, pt: { ...c.pt, fixed: [0, 1] } })).toEqual({ f: 0, r: 1, changed: true });
	});
});

describe("a row of several cards", () => {
	const pt = (fixed: [number, number] | null) =>
		card(null, { pt: { others: [0, 0], untilEndOfTurn: [0, 0], fixed } });
	it("is the value they share, nothing, or mixed", () => {
		expect(sharedPtRow([pt([4, 4]), pt([4, 4])], "fixed")).toEqual([4, 4]);
		expect(sharedPtRow([pt(null), pt(null)], "fixed")).toBeNull();
		expect(sharedPtRow([pt(null), pt([4, 4])], "fixed")).toBe("mixed");
		expect(sharedPtRow([pt([4, 4]), pt([4, 5])], "fixed")).toBe("mixed");
		expect(sharedPtRow([pt(null), pt([4, 4])], "others")).toEqual([0, 0]);
	});
	it("a card that was not a creature shows the one that is set", () => {
		expect(ptOf(pt([4, 4]))).toEqual({ f: 4, r: 4, changed: true });
	});
});
