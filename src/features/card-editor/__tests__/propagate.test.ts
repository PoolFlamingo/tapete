import { describe, expect, it } from "vitest";
import type { CardEdits } from "@/bindings/CardEdits";
import type { DeckCard } from "@/bindings/DeckCard";
import { applyEdits, copiesOf } from "@/features/card-editor/propagate";
import { emptySlots } from "@/lib/deck-ops";
import { NEUTRAL_EDITS } from "@/lib/image-url";

const card = (id: string, blob: string | null): DeckCard => ({
	...emptySlots(1)[0],
	id,
	front: blob ? { blob, width: 10, height: 14, origin: "upload" } : null,
});

const edits: CardEdits = {
	rotation: "r90",
	crop: { zoom: 1.5, offsetX: 0.1, offsetY: -0.2 },
	adjust: { ...NEUTRAL_EDITS.adjust, brightness: 20, contrast: -10 },
};

describe("propagar la edición de una carta", () => {
	const deck = [
		card("a1", "bolt"),
		card("b", "elfo"),
		card("a2", "bolt"),
		card("hueco", null),
		card("a3", "bolt"),
	];
	const a1 = deck[0];

	it("las copias son las otras con la misma imagen", () => {
		expect(copiesOf(deck, a1).map((c) => c.id)).toEqual(["a2", "a3"]);
		expect(copiesOf(deck, deck[1])).toEqual([]);
	});

	it("una carta sin imagen no tiene copias (aunque haya otros huecos)", () => {
		const withBlanks = [...deck, card("hueco2", null)];
		expect(copiesOf(withBlanks, deck[3])).toEqual([]);
	});

	it("solo esta carta: el resto queda intacto (mismo objeto)", () => {
		const r = applyEdits(deck, a1, edits, "carta");
		expect(r[0].edits).toBe(edits);
		for (const i of [1, 2, 3, 4]) expect(r[i]).toBe(deck[i]);
	});

	it("a sus copias: giro, encuadre y retoques, y nada a las demás", () => {
		const r = applyEdits(deck, a1, edits, "copias");
		expect(r[0].edits).toEqual(edits);
		expect(r[2].edits).toEqual(edits);
		expect(r[4].edits).toEqual(edits);
		expect(r[1]).toBe(deck[1]);
		expect(r[3]).toBe(deck[3]);
	});

	it("a todas: la carta entera y en las demás solo el color", () => {
		const another = { ...deck[1], edits: { ...NEUTRAL_EDITS, rotation: "r180" as const } };
		const d = [a1, another, deck[2], deck[3]];
		const r = applyEdits(d, a1, edits, "todas");
		expect(r[0].edits).toEqual(edits);
		expect(r[1].edits.rotation).toBe("r180");
		expect(r[1].edits.crop).toEqual(NEUTRAL_EDITS.crop);
		expect(r[1].edits.adjust).toEqual(edits.adjust);
		// Las copias también reciben solo el color con «todas».
		expect(r[2].edits.rotation).toBe("r0");
		expect(r[2].edits.adjust).toEqual(edits.adjust);
		// Sin imagen no se toca.
		expect(r[3]).toBe(deck[3]);
	});

	it("no cambia el orden ni el número de cartas", () => {
		for (const scope of ["carta", "copias", "todas"] as const) {
			const r = applyEdits(deck, a1, edits, scope);
			expect(r.map((c) => c.id)).toEqual(deck.map((c) => c.id));
		}
	});
});
