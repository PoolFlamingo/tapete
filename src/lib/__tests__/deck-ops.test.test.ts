import { describe, expect, it } from "vitest";
import type { DeckCard } from "@/bindings/DeckCard";
import {
	duplicateCards,
	emptySlots,
	insertCards,
	moveCard,
	moveGroup,
	removeEntries,
} from "@/lib/deck-ops";

let n = 0;
const id = () => `n${n++}`;
const ids = (c: DeckCard[]) => c.map((x) => x.id);
const base = () =>
	emptySlots(
		5,
		(() => {
			let i = 0;
			return () => `c${i++}`;
		})(),
	);

describe("operaciones sobre las cartas", () => {
	it("mover lleva la carta a su sitio", () => {
		expect(ids(moveCard(base(), 0, 3))).toEqual(["c1", "c2", "c3", "c0", "c4"]);
		expect(ids(moveCard(base(), 4, 0))).toEqual(["c4", "c0", "c1", "c2", "c3"]);
		expect(ids(moveCard(base(), 1, 99))).toEqual(["c0", "c2", "c3", "c4", "c1"]);
	});

	it("mover un grupo conserva su orden", () => {
		expect(ids(moveGroup(base(), ["c3", "c1"], 0))).toEqual(["c1", "c3", "c0", "c2", "c4"]);
	});

	it("duplicar pone la copia detrás y desfijada", () => {
		const c = base();
		c[1] = { ...c[1], locked: true };
		const r = duplicateCards(c, ["c1"], id);
		expect(r).toHaveLength(6);
		expect(r[2].id).not.toBe("c1");
		expect(r[2].locked).toBe(false);
	});

	it("quitar e insertar", () => {
		expect(ids(removeEntries(base(), ["c0", "c4"]))).toEqual(["c1", "c2", "c3"]);
		const fresh = emptySlots(2, id);
		expect(ids(insertCards(base(), fresh, 1)).slice(0, 3)).toEqual([
			"c0",
			fresh[0].id,
			fresh[1].id,
		]);
	});
});
