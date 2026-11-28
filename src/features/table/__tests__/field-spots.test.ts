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

describe("puestos del campo", () => {
	it("la adjunta asoma por arriba a la izquierda de su carta", () => {
		const cards = { 1: card(1), 2: card(2, { pos: { x: 0, y: 0 }, adjuntaA: 1 }) };
		const { puestos: spots, hijas: childIds } = battlefieldSpots([1, 2], cards, layout);
		expect(spots.get(1)).toEqual({ x: 500, y: 250 });
		expect(spots.get(2)).toMatchObject({ x: 500 - PEEK * 100, y: 250 - PEEK * 140, z: 4 });
		expect(childIds.get(1)).toEqual([2]);
	});
	it("la amontonada se separa solo 4 px", () => {
		const cards = { 1: card(1), 2: card(2, { agrupadaBajo: 1 }) };
		const { puestos: spots } = battlefieldSpots([1, 2], cards, layout);
		expect(spots.get(2)).toMatchObject({ x: 496, y: 246 });
	});
	it("al llevar la carta, la acompañan sus adjuntas, y no las que ya van", () => {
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
	it("lo que cuelga de mi carta desde el campo de otro se pinta junto a ella", () => {
		const battlefield = { tipo: "de", jugador: 1, zona: "campo" };
		const mine = { tipo: "de", jugador: 0, zona: "campo" };
		const cards = {
			1: card(1, { zona: mine } as Partial<CardView>),
			// El aura del otro, sobre mi criatura.
			2: card(2, { zona: battlefield, adjuntaA: 1 } as Partial<CardView>),
			// Otra carta suya, sin relación.
			3: card(3, { zona: battlefield } as Partial<CardView>),
		};
		const all = withOthersCards([1], cards);
		expect(all).toEqual([1, 2]);
		const { puestos: spots } = battlefieldSpots(all, cards, layout);
		expect(spots.get(2)).toBeDefined();
		expect(withOthersCards([3], cards)).toEqual([3]);
	});
});
