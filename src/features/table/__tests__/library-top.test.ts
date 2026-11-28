import { describe, expect, it } from "vitest";
import type { CardView } from "@/bindings/CardView";
import { revealedTopCard } from "../library-top";

const card = (id: number, revealed: boolean) => ({ id, revelada: revealed }) as unknown as CardView;

function table(visible: boolean, revealed: boolean, always = false) {
	return {
		jugadores: { 0: { deArribaRevelada: always } },
		zonas: { "0:biblioteca": { visibles: visible ? [[0, 7]] : [] } },
		cartas: { 7: card(7, revealed) },
	} as never;
}

describe("la de arriba de la biblioteca", () => {
	it("se enseña si se acaba de revelar", () => {
		expect(revealedTopCard(table(true, true), 0)?.id).toBe(7);
	});
	it("se enseña si se juega con la de arriba revelada", () => {
		expect(revealedTopCard(table(true, false, true), 0)?.id).toBe(7);
	});
	it("mirarla no la enseña, y si no se conoce tampoco", () => {
		expect(revealedTopCard(table(true, false), 0)).toBeNull();
		expect(revealedTopCard(table(false, true), 0)).toBeNull();
	});
});
