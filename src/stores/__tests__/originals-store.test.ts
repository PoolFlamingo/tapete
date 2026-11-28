import { describe, expect, it } from "vitest";
import type { CardView } from "@/bindings/CardView";
import type { ImageRef } from "@/bindings/ImageRef";
import { withOriginals } from "../originals-store";

const scry = (id: string, face = 0): ImageRef => ({
	tipo: "scryfall",
	id,
	cara: face,
	url: `u/${id}`,
});

function makeCard(owner: number, scryfallId: string | null, faces: ImageRef[]): CardView {
	return {
		id: 1,
		dueno: owner,
		origen: { scryfallId, caras: faces, nombre: "X" },
	} as unknown as CardView;
}

describe("conOriginales", () => {
	const faces = { "id-en": [scry("id-es")] };

	it("cambia las caras si el dueño está en el modo y la impresión ya está resuelta", () => {
		const c = makeCard(1, "id-en", [scry("id-en")]);
		const r = withOriginals(c, { modos: { 1: true }, sinImagen: {}, caras: faces });
		expect(r.origen?.caras).toEqual([scry("id-es")]);
		// No toca la original.
		expect(c.origen?.caras).toEqual([scry("id-en")]);
	});

	it("deja la misma carta si el dueño no está en el modo, no hay vínculo o falta la resolución", () => {
		const c = makeCard(1, "id-en", [scry("id-en")]);
		expect(withOriginals(c, { modos: { 2: true }, sinImagen: {}, caras: faces })).toBe(c);
		const without = makeCard(1, null, [scry("x")]);
		expect(withOriginals(without, { modos: { 1: true }, sinImagen: {}, caras: faces })).toBe(
			without,
		);
		expect(withOriginals(c, { modos: { 1: true }, sinImagen: {}, caras: {} })).toBe(c);
		// «Vacío»: no hay otra impresión.
		expect(withOriginals(c, { modos: { 1: true }, sinImagen: {}, caras: { "id-en": [] } })).toBe(c);
	});

	it("de una carta de dos caras con solo una resuelta, la otra se queda", () => {
		const c = makeCard(1, "id-en", [scry("id-en", 0), scry("id-en", 1)]);
		const r = withOriginals(c, { modos: { 1: true }, sinImagen: {}, caras: faces });
		expect(r.origen?.caras).toEqual([scry("id-es"), scry("id-en", 1)]);
	});

	it("una carta sin su imagen propia (en una repetición) va con su original aunque su dueño no esté en el modo", () => {
		const c = makeCard(2, "id-en", [scry("id-en")]);
		const r = withOriginals(c, { modos: {}, sinImagen: { "id-en": true }, caras: faces });
		expect(r.origen?.caras).toEqual([scry("id-es")]);
		// Las demás de ese jugador, como estaban.
		const other = makeCard(2, "otra", [scry("otra")]);
		expect(withOriginals(other, { modos: {}, sinImagen: { "id-en": true }, caras: faces })).toBe(
			other,
		);
	});
});
