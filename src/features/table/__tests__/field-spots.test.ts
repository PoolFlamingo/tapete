import { describe, expect, it } from "vitest";
import type { CardView } from "@/bindings/CardView";
import type { BoardLayout } from "../board-layout";
import {
	battlefieldSpots,
	cardItHangsFrom,
	followers,
	PEEK,
	withOthersCards,
} from "../field-spots";

const layout = {
	battlefield: { x: 0, y: 0, w: 1000, h: 500 },
	card: { w: 100, h: 140 },
} as unknown as Pick<BoardLayout, "battlefield" | "card">;

function card(id: number, extra: Partial<CardView> = {}): CardView {
	return {
		id,
		pos: { x: 5000, y: 5000 },
		z: 5,
		attachedTo: null,
		groupedUnder: null,
		...extra,
	} as unknown as CardView;
}

describe("battlefield spots", () => {
	it("the attached card peeks out at the top left of its card", () => {
		const cards = { 1: card(1), 2: card(2, { pos: { x: 0, y: 0 }, attachedTo: 1 }) };
		const { placed: spots, children: childIds } = battlefieldSpots([1, 2], cards, layout);
		expect(spots.get(1)).toEqual({ x: 500, y: 250 });
		expect(spots.get(2)).toMatchObject({ x: 500 - PEEK * 100, y: 250 - PEEK * 140, z: 4 });
		expect(childIds.get(1)).toEqual([2]);
	});
	it("a piled card is offset by just 4 px", () => {
		const cards = { 1: card(1), 2: card(2, { groupedUnder: 1 }) };
		const { placed: spots } = battlefieldSpots([1, 2], cards, layout);
		expect(spots.get(2)).toMatchObject({ x: 496, y: 246 });
	});
	it("a card placed next to the edge is seen whole, also on a phone", () => {
		const phone = { battlefield: { x: 100, y: 0, w: 400, h: 500 }, card: { w: 90, h: 126 } };
		const cards = {
			1: card(1, { pos: { x: 600, y: 4800 } }),
			2: card(2, { pos: { x: 10000, y: 0 } }),
			3: card(3, { pos: { x: 2400, y: 4800 } }),
		} as Record<number, CardView>;
		const { placed } = battlefieldSpots(
			[1, 2, 3],
			cards,
			phone as unknown as Parameters<typeof battlefieldSpots>[2],
		);
		expect(placed.get(1)).toEqual({ x: 145, y: 240 });
		expect(placed.get(2)).toEqual({ x: 455, y: 0 });
		expect(placed.get(3)).toEqual({ x: 196, y: 240 });
	});
	it("when moving the card, its attachments go with it, and not those already going", () => {
		const cards = {
			1: card(1),
			2: card(2, { attachedTo: 1 }),
			3: card(3, { attachedTo: 1 }),
			4: card(4, { pos: { x: 100, y: 100 } }),
		};
		const { children: childIds } = battlefieldSpots([1, 2, 3, 4], cards, layout);
		expect(followers([1], childIds)).toEqual([2, 3]);
		expect(followers([1, 3], childIds)).toEqual([2]);
		expect(followers([4], childIds)).toEqual([]);
	});
	it("what a card in the middle of a pile carries is painted too, and goes with the pile", () => {
		const cards = {
			1: card(1),
			2: card(2, { groupedUnder: 1 }),
			3: card(3, { attachedTo: 2 }),
			4: card(4, { attachedTo: 1 }),
		};
		const { placed: spots, children: childIds } = battlefieldSpots([1, 2, 3, 4], cards, layout);
		expect(spots.get(2)).toMatchObject({ x: 496, y: 246 });
		expect(spots.get(3)).toMatchObject({ x: 500 - PEEK * 100 * 2 });
		// Each one in its place: none covers another.
		expect(new Set([...spots.values()].map((p) => p.x)).size).toBe(4);
		expect(followers([1], childIds)).toEqual([2, 3, 4]);
		expect(cardItHangsFrom(cards[3], cards)).toBe(1);
		expect(cardItHangsFrom(cards[1], cards)).toBeNull();
	});
	it("what hangs from my card from someone else's battlefield is drawn next to it", () => {
		const battlefield = { type: "owned", player: 1, zone: "battlefield" };
		const mine = { type: "owned", player: 0, zone: "battlefield" };
		const cards = {
			1: card(1, { zone: mine } as Partial<CardView>),
			// The other player's aura, on my creature.
			2: card(2, { zone: battlefield, attachedTo: 1 } as Partial<CardView>),
			// Another card of theirs, unrelated.
			3: card(3, { zone: battlefield } as Partial<CardView>),
		};
		const all = withOthersCards([1], cards);
		expect(all).toEqual([1, 2]);
		const { placed: spots } = battlefieldSpots(all, cards, layout);
		expect(spots.get(2)).toBeDefined();
		expect(withOthersCards([3], cards)).toEqual([3]);
	});
});
