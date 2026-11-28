import { describe, expect, it } from "vitest";
import type { DeckCard } from "@/bindings/DeckCard";
import { applyReapplied, cardBadges, listToReapply, nameFromFile } from "@/lib/cards";
import { emptySlots } from "@/lib/deck-ops";

function makeCard(id: string, name: string, extra: Partial<DeckCard> = {}): DeckCard {
	const [b] = emptySlots(1);
	return {
		...b,
		id,
		source: { kind: "scryfall", scryfallId: `sf-${id}` },
		meta: { ...b.meta, name: name, set: "cmm", collectorNumber: "1" },
		...extra,
	};
}

describe("reaplicar idioma", () => {
	it("pide solo las cartas de Scryfall no fijadas, una línea por copia", () => {
		const cs = [
			makeCard("a", "Sol Ring"),
			makeCard("b", "Forest", { locked: true }),
			{ ...makeCard("c", "Mía"), source: { kind: "custom" } as const },
			makeCard("d", "Sol Ring"),
		];
		const { lista: list, ids } = listToReapply(cs);
		expect(ids).toEqual(["a", "d"]);
		expect(list.lines.map((l) => [l.lineNo, l.name, l.qty, l.set])).toEqual([
			[1, "Sol Ring", 1, "cmm"],
			[2, "Sol Ring", 1, "cmm"],
		]);
	});

	it("conserva id, retoques y fijado, y salta las no resueltas", () => {
		const a = makeCard("a", "Uno");
		a.edits = { ...a.edits, rotation: "r90" };
		const b = makeCard("b", "Dos");
		const c = makeCard("c", "Tres");
		const updatedA = makeCard("x", "Uno ES", { meta: { ...a.meta, lang: "es" } });
		const updatedC = makeCard("y", "Tres ES", { meta: { ...c.meta, name: "Tres ES", lang: "es" } });
		// La línea 2 (b) no se resolvió: llegan solo dos cartas, en orden.
		const r = applyReapplied([a, b, c], ["a", "b", "c"], [updatedA, updatedC], [2]);
		expect(r.map((x) => x.id)).toEqual(["a", "b", "c"]);
		expect(r[0].meta.lang).toBe("es");
		expect(r[0].edits.rotation).toBe("r90");
		expect(r[1]).toBe(b);
		expect(r[2].meta.name).toBe("Tres ES");
	});

	it("un reverso elegido a mano no se pierde", () => {
		const img = { blob: "f".repeat(64), width: 1, height: 1, origin: "upload" as const };
		const a = makeCard("a", "Uno", { back: { kind: "custom", image: img } });
		const r = applyReapplied([a], ["a"], [makeCard("x", "Uno")], []);
		expect(r[0].back).toEqual({ kind: "custom", image: img });
	});
});

describe("marcas y nombres", () => {
	it("insignias según el origen y el estado de la imagen", () => {
		const c = makeCard("a", "X", {
			meta: { ...makeCard("a", "X").meta, langFallback: true, imageStatus: "lowres" },
		});
		expect(cardBadges(c).map((i) => i.texto)).toEqual(["↩ EN", "LOWRES"]);
		expect(cardBadges({ ...c, source: { kind: "custom" } }).map((i) => i.texto)[0]).toBe("CUSTOM");
		// Vinculada: a Scryfall o a una ficha que Scryfall no tiene (Cockatrice).
		expect(
			cardBadges({ ...c, source: { kind: "custom", scryfallId: "sf" } }).map((i) => i.texto)[0],
		).toBe("CUSTOM ↔");
		expect(
			cardBadges({
				...c,
				source: { kind: "custom", externa: { fuente: "cockatrice", id: "k1" } },
			}).map((i) => i.texto)[0],
		).toBe("CUSTOM ↔");
	});

	it("una carta diseñada solo lleva la marca de su diseño", () => {
		const c = makeCard("a", "X", {
			meta: { ...makeCard("a", "X").meta, langFallback: true, imageStatus: "lowres" },
		});
		const withDesign = (status: "draft" | "ready") =>
			({ ...c, design: { status } }) as unknown as DeckCard;
		expect(cardBadges(withDesign("draft")).map((i) => i.texto)).toEqual(["BORRADOR"]);
		expect(cardBadges(withDesign("ready")).map((i) => i.texto)).toEqual(["PROXY"]);
	});

	it("el nombre de un fichero sin carpeta ni extensión", () => {
		expect(nameFromFile("/home/p/Mi carta.final.png")).toBe("Mi carta.final");
		expect(nameFromFile("C:\\x\\dorso.jpg")).toBe("dorso");
	});

	it("quita la numeración de las carpetas de proxies y las marcas del final", () => {
		expect(nameFromFile("/p/0001 - Atraxa, voz de los magistrados.png")).toBe(
			"Atraxa, voz de los magistrados",
		);
		expect(nameFromFile("T003 - Goblin Shaman.png")).toBe("Goblin Shaman");
		expect(nameFromFile("12. Sol Ring.jpg")).toBe("Sol Ring");
		expect(nameFromFile("07_Cultivate.png")).toBe("Cultivate");
		expect(nameFromFile("0013 - Fábula del rompe espejos (1).png")).toBe(
			"Fábula del rompe espejos",
		);
		expect(nameFromFile("0002 - Anillo solar ~2.png")).toBe("Anillo solar");
	});

	it("no toca los nombres que empiezan por un número de verdad", () => {
		expect(nameFromFile("1996 World Champion.png")).toBe("1996 World Champion");
		expect(nameFromFile("Borrowing 100,000 Arrows.png")).toBe("Borrowing 100,000 Arrows");
		// Si solo hay número, se queda el nombre tal cual.
		expect(nameFromFile("0001 - .png")).toBe("0001 -");
		expect(nameFromFile("0042.png")).toBe("0042");
	});
});
