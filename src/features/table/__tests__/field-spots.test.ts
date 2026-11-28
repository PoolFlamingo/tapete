import { describe, expect, it } from "vitest";
import type { CardView } from "@/bindings/CardView";
import type { BoardLayout } from "../board-layout";
import { battlefieldSpots, followers, PEEK, withOthersCards } from "../field-spots";

const layout = {
	campo: { x: 0, y: 0, w: 1000, h: 500 },
	carta: { w: 100, h: 140 },
} as unknown as Pick<BoardLayout, "campo" | "carta">;

function card(id: number, extra: Partial<CardView> = {}): CardView {
	return {
		id,
		pos: { x: 5000, y: 5000 },
		z: 5,
		adjuntaA: null,
		agrupadaBajo: null,
		...extra,
	} as unknown as CardView;
}

describe("battlefield spots", () => {
	it("the attached card peeks out at the top left of its card", () => {
		const cards = { 1: card(1), 2: card(2, { pos: { x: 0, y: 0 }, adjuntaA: 1 }) };
		const { puestos: spots, hijas: childIds } = battlefieldSpots([1, 2], cards, layout);
		expect(spots.get(1)).toEqual({ x: 500, y: 250 });
		expect(spots.get(2)).toMatchObject({ x: 500 - PEEK * 100, y: 250 - PEEK * 140, z: 4 });
		expect(childIds.get(1)).toEqual([2]);
	});
	it("a piled card is offset by just 4 px", () => {
		const cards = { 1: card(1), 2: card(2, { agrupadaBajo: 1 }) };
		const { puestos: spots } = battlefieldSpots([1, 2], cards, layout);
		expect(spots.get(2)).toMatchObject({ x: 496, y: 246 });
	});
	it("when moving the card, its attachments go with it, and not those already going", () => {
		const cards = {
			1: card(1),
			2: card(2, { adjuntaA: 1 }),
			3: card(3, { adjuntaA: 1 }),
			4: card(4, { pos: { x: 100, y: 100 } }),
		};
		const { hijas: childIds } = battlefieldSpots([1, 2, 3, 4], cards, layout);
		expect(followers([1], childIds)).toEqual([2, 3]);
		expect(followers([1, 3], childIds)).toEqual([2]);
		expect(followers([4], childIds)).toEqual([]);
	});
	it("what hangs from my card from someone else's battlefield is drawn next to it", () => {
		const battlefield = { tipo: "de", jugador: 1, zona: "campo" };
		const mine = { tipo: "de", jugador: 0, zona: "campo" };
		const cards = {
			1: card(1, { zona: mine } as Partial<CardView>),
			// The other player's aura, on my creature.
			2: card(2, { zona: battlefield, adjuntaA: 1 } as Partial<CardView>),
			// Another card of theirs, unrelated.
			3: card(3, { zona: battlefield } as Partial<CardView>),
		};
		const all = withOthersCards([1], cards);
		expect(all).toEqual([1, 2]);
		const { puestos: spots } = battlefieldSpots(all, cards, layout);
		expect(spots.get(2)).toBeDefined();
		expect(withOthersCards([3], cards)).toEqual([3]);
	});
});
