import { describe, expect, it } from "vitest";
import type { CardView } from "@/bindings/CardView";
import type { EffectOffer } from "@/bindings/EffectOffer";
import { EMPTY_TABLE, type Table } from "@/stores/table-store";
import { fixed, NOTHING, visibleOffers } from "../linked/logic";
import { hasSoulbond, matesOf, pairsOfferedBy, partnerOf } from "../linked/pairs";

const bond: EffectOffer = {
	text: "As long as this creature is paired with another creature, each of those creatures gets +1/+1",
	face: 0,
	when: "enters",
	does: {
		type: "effect",
		gives: { ...NOTHING, power: fixed(1), toughness: fixed(1) },
		to: { type: "pair" },
		lasts: { type: "whileSource" },
		condition: null,
		snapshot: false,
	},
	chooseType: false,
};

function creature(id: number, zone: string, soulbond = false, rest: object = {}): CardView {
	return {
		id,
		zone: { type: "owned", player: 0, zone },
		owner: 0,
		controller: 0,
		face: 0,
		faceDown: false,
		phasedOut: false,
		groupedUnder: null,
		counters: {},
		keywords: [],
		pt: { others: [0, 0], untilEndOfTurn: [0, 0], fixed: null },
		origin: {
			name: `Card ${id}`,
			info: {
				kind: "Creature — Human",
				isCreature: true,
				power: "2",
				toughness: "2",
				keywords: [],
				...(soulbond ? { pairText: bond.text, offers: [bond] } : {}),
			},
		},
		...rest,
	} as unknown as CardView;
}

const table = (cards: CardView[], pairs: [number, number][] = []): Table => ({
	...EMPTY_TABLE,
	me: 0,
	cards: Object.fromEntries(cards.map((c) => [c.id, c])),
	general: { linked: [], holds: [], pairs } as unknown as Table["general"],
});

describe("paired creatures", () => {
	const [soul, soulInHand] = [creature(1, "battlefield", true), creature(1, "hand", true)];
	const [mate, mateInHand] = [creature(2, "battlefield"), creature(2, "hand")];
	const third = creature(3, "battlefield");

	it("says who is paired with whom", () => {
		expect([1, 2, 3].map((id) => partnerOf([[1, 2]], id))).toEqual([2, 1, null]);
		expect(partnerOf(undefined, 1)).toBeNull();
	});

	it("only another creature of mine that is not paired will do", () => {
		const land = creature(4, "battlefield", false, {
			origin: { name: "Forest", info: { kind: "Land", keywords: [] } },
		});
		const theirs = creature(5, "battlefield", false, { controller: 1 });
		const out = creature(6, "battlefield", false, { phasedOut: true });
		const all = table([soul, mate, third, land, theirs, out]).cards;
		expect(matesOf(1, all, [], 0)).toEqual([2, 3]);
		expect(matesOf(1, all, [[2, 3]], 0)).toEqual([]);
		expect(matesOf(1, all, [[1, 2]], 0)).toEqual([]);
	});

	it("is offered when the one with Soulbond enters, and when another does with it there", () => {
		const offered = (from: CardView[], to: CardView[], pairs: [number, number][] = []) =>
			pairsOfferedBy(table(from), table(to, pairs), 0);
		expect(offered([soulInHand, mate], [soul, mate])).toEqual([{ card: 1, pair: 2 }]);
		expect(offered([soulInHand, mate, third], [soul, mate, third])).toEqual([
			{ card: 1, pair: null },
		]);
		expect(offered([soul, mateInHand, third], [soul, mate, third])).toEqual([{ card: 1, pair: 2 }]);
		// Alone, already paired, or with nothing entering: no.
		expect(offered([soulInHand], [soul])).toEqual([]);
		expect(offered([soul, third, mateInHand], [soul, third, mate], [[1, 3]])).toEqual([]);
		expect(offered([soul, mate], [soul, { ...mate, tapped: true }])).toEqual([]);
		// Without Soulbond there is nothing to offer.
		expect(offered([third, mateInHand], [third, mate])).toEqual([]);
	});

	it("knows Soulbond also in a game saved before, and never face down", () => {
		const old = creature(1, "battlefield");
		expect(hasSoulbond(old)).toBe(false);
		old.origin?.info.keywords.push("Soulbond");
		expect(hasSoulbond(old)).toBe(true);
		expect(hasSoulbond({ ...soul, faceDown: true })).toBe(false);
	});

	it("what it gives to both is not one more offer: it comes with the pair", () => {
		expect(visibleOffers(soul)).toEqual([]);
	});
});
