import { describe, expect, it } from "vitest";
import type { CardView } from "@/bindings/CardView";
import type { ImageRef } from "@/bindings/ImageRef";
import { withOriginals } from "../originals-store";

const scry = (id: string, face = 0): ImageRef => ({
	type: "scryfall",
	id,
	face: face,
	url: `u/${id}`,
});

function makeCard(owner: number, scryfallId: string | null, faces: ImageRef[]): CardView {
	return {
		id: 1,
		owner: owner,
		origin: { scryfallId, faces: faces, name: "X" },
	} as unknown as CardView;
}

describe("withOriginals", () => {
	const faces = { "id-en": [scry("id-es")] };

	it("swaps the faces if the owner is in the mode and the printing is already resolved", () => {
		const c = makeCard(1, "id-en", [scry("id-en")]);
		const r = withOriginals(c, { modes: { 1: true }, withoutImage: {}, faces: faces });
		expect(r.origin?.faces).toEqual([scry("id-es")]);
		// Does not touch the original.
		expect(c.origin?.faces).toEqual([scry("id-en")]);
	});

	it("leaves the same card if the owner is not in the mode, there is no link or the resolution is missing", () => {
		const c = makeCard(1, "id-en", [scry("id-en")]);
		expect(withOriginals(c, { modes: { 2: true }, withoutImage: {}, faces: faces })).toBe(c);
		const without = makeCard(1, null, [scry("x")]);
		expect(withOriginals(without, { modes: { 1: true }, withoutImage: {}, faces: faces })).toBe(
			without,
		);
		expect(withOriginals(c, { modes: { 1: true }, withoutImage: {}, faces: {} })).toBe(c);
		// «Empty»: there is no other printing.
		expect(withOriginals(c, { modes: { 1: true }, withoutImage: {}, faces: { "id-en": [] } })).toBe(
			c,
		);
	});

	it("of a two-faced card with only one resolved, the other stays", () => {
		const c = makeCard(1, "id-en", [scry("id-en", 0), scry("id-en", 1)]);
		const r = withOriginals(c, { modes: { 1: true }, withoutImage: {}, faces: faces });
		expect(r.origin?.faces).toEqual([scry("id-es"), scry("id-en", 1)]);
	});

	it("a card without its own image (in a replay) goes with its original even if its owner is not in the mode", () => {
		const c = makeCard(2, "id-en", [scry("id-en")]);
		const r = withOriginals(c, { modes: {}, withoutImage: { "id-en": true }, faces: faces });
		expect(r.origin?.faces).toEqual([scry("id-es")]);
		// That player's other cards, as they were.
		const other = makeCard(2, "otra", [scry("otra")]);
		expect(withOriginals(other, { modes: {}, withoutImage: { "id-en": true }, faces: faces })).toBe(
			other,
		);
	});
});
