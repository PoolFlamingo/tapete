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

describe("propagating the edit of a card", () => {
	const deck = [
		card("a1", "bolt"),
		card("b", "elfo"),
		card("a2", "bolt"),
		card("hueco", null),
		card("a3", "bolt"),
	];
	const a1 = deck[0];

	it("copies are the others with the same image", () => {
		expect(copiesOf(deck, a1).map((c) => c.id)).toEqual(["a2", "a3"]);
		expect(copiesOf(deck, deck[1])).toEqual([]);
	});

	it("a card with no image has no copies (even if there are other empty slots)", () => {
		const withBlanks = [...deck, card("hueco2", null)];
		expect(copiesOf(withBlanks, deck[3])).toEqual([]);
	});

	it("this card only: the rest stays untouched (same object)", () => {
		const r = applyEdits(deck, a1, edits, "carta");
		expect(r[0].edits).toBe(edits);
		for (const i of [1, 2, 3, 4]) expect(r[i]).toBe(deck[i]);
	});

	it("to its copies: rotation, framing and adjustments, and nothing to the others", () => {
		const r = applyEdits(deck, a1, edits, "copias");
		expect(r[0].edits).toEqual(edits);
		expect(r[2].edits).toEqual(edits);
		expect(r[4].edits).toEqual(edits);
		expect(r[1]).toBe(deck[1]);
		expect(r[3]).toBe(deck[3]);
	});

	it("to all: the whole card, and only the color on the others", () => {
		const another = { ...deck[1], edits: { ...NEUTRAL_EDITS, rotation: "r180" as const } };
		const d = [a1, another, deck[2], deck[3]];
		const r = applyEdits(d, a1, edits, "todas");
		expect(r[0].edits).toEqual(edits);
		expect(r[1].edits.rotation).toBe("r180");
		expect(r[1].edits.crop).toEqual(NEUTRAL_EDITS.crop);
		expect(r[1].edits.adjust).toEqual(edits.adjust);
		// Copies also get only the color with “todas”.
		expect(r[2].edits.rotation).toBe("r0");
		expect(r[2].edits.adjust).toEqual(edits.adjust);
		// Without an image it is not touched.
		expect(r[3]).toBe(deck[3]);
	});

	it("does not change the order or the number of cards", () => {
		for (const scope of ["carta", "copias", "todas"] as const) {
			const r = applyEdits(deck, a1, edits, scope);
			expect(r.map((c) => c.id)).toEqual(deck.map((c) => c.id));
		}
	});
});
