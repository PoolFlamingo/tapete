import { describe, expect, it } from "vitest";
import type { BeforeDesign } from "@/bindings/BeforeDesign";
import type { CardDesign } from "@/bindings/CardDesign";
import type { DeckCard } from "@/bindings/DeckCard";
import type { FaceImage } from "@/bindings/FaceImage";
import { emptySlots } from "@/lib/deck-ops";
import {
	applyToDeck,
	beforeDesignOf,
	groupCards,
	neighbor,
	removeDesign,
	scryfallIdOf,
	stateOf,
	usedNumbers,
	withVariant,
} from "../groups";

const img = (c: string): FaceImage => ({
	blob: c.repeat(64),
	width: 10,
	height: 14,
	origin: "upload",
});

function makeCard(id: string, scryfallId: string | null, extra: Partial<DeckCard> = {}): DeckCard {
	const [b] = emptySlots(1);
	return {
		...b,
		id,
		source: scryfallId ? { kind: "scryfall", scryfallId } : { kind: "custom" },
		front: img("a"),
		meta: { ...b.meta, name: `carta ${id}` },
		...extra,
	};
}

function makeDesign(
	cardNumber: string,
	status: CardDesign["status"] = "draft",
	before?: BeforeDesign,
): CardDesign {
	const [b] = emptySlots(1);
	return {
		version: 1,
		status,
		style: "borderless",
		faces: [],
		before: before ?? {
			source: { kind: "scryfall", scryfallId: "x" },
			back: b.back,
			edits: b.edits,
		},
		footer: { number: cardNumber, numberManual: false },
	} as unknown as CardDesign;
}

describe("scryfallDe", () => {
	it("da el id de Scryfall de cartas, tokens y propias vinculadas", () => {
		expect(scryfallIdOf(makeCard("a", "s1"))).toBe("s1");
		expect(scryfallIdOf(makeCard("t", null, { source: { kind: "token", scryfallId: "tk" } }))).toBe(
			"tk",
		);
		expect(
			scryfallIdOf(makeCard("p", null, { source: { kind: "custom", scryfallId: "s9" } })),
		).toBe("s9");
	});

	it("las propias sin vincular y los huecos no tienen", () => {
		expect(scryfallIdOf(makeCard("p", null))).toBeNull();
		expect(scryfallIdOf(emptySlots(1)[0])).toBeNull();
	});
});

describe("agrupar", () => {
	it("junta las copias de la misma carta y respeta el orden de aparición", () => {
		const gs = groupCards([makeCard("a", "s1"), makeCard("b", "s2"), makeCard("c", "s1")]);
		expect(gs.map((g) => g.clave)).toEqual(["s:s1", "s:s2"]);
		expect(gs[0].cartas.map((c) => c.id)).toEqual(["a", "c"]);
		expect(gs[0].scryfallId).toBe("s1");
	});

	it("una propia vinculada va con las copias de Scryfall de esa carta", () => {
		const gs = groupCards([
			makeCard("a", "s1"),
			makeCard("p", null, { source: { kind: "custom", scryfallId: "s1" } }),
		]);
		expect(gs).toHaveLength(1);
		expect(gs[0].cartas.map((c) => c.id)).toEqual(["a", "p"]);
	});

	it("las propias sin vincular van sueltas, una por carta", () => {
		const gs = groupCards([makeCard("p1", null), makeCard("p2", null)]);
		expect(gs.map((g) => [g.clave, g.scryfallId])).toEqual([
			["c:p1", null],
			["c:p2", null],
		]);
	});

	it("los huecos en blanco no salen; un deck vacío no da grupos", () => {
		expect(groupCards(emptySlots(3))).toEqual([]);
		expect(groupCards([])).toEqual([]);
	});

	it("las fichas de Cockatrice vinculadas se juntan por ficha y se pueden diseñar", () => {
		const kelp = { kind: "custom", externa: { fuente: "cockatrice", id: "k1" } } as const;
		const gs = groupCards([
			makeCard("a", null, { source: kelp }),
			makeCard("b", null, { source: kelp }),
			makeCard("c", null, {
				source: { kind: "custom", externa: { fuente: "cockatrice", id: "k2" } },
			}),
		]);
		expect(gs.map((g) => [g.clave, g.scryfallId, g.vinculada, g.cartas.length])).toEqual([
			["e:cockatrice:k1", null, true, 2],
			["e:cockatrice:k2", null, true, 1],
		]);
		expect(stateOf(gs[0])).toBe("sinDiseno");
	});

	it("un token y una carta con el mismo id de Scryfall van juntos", () => {
		const gs = groupCards([
			makeCard("a", "s1"),
			makeCard("t", null, { source: { kind: "token", scryfallId: "s1" } }),
		]);
		expect(gs).toHaveLength(1);
	});
});

describe("estadoDe", () => {
	it("sin vincular, sin diseño, borrador y listo", () => {
		const [loose] = groupCards([makeCard("p", null)]);
		expect(stateOf(loose)).toBe("sinVincular");
		const [sin] = groupCards([makeCard("a", "s1")]);
		expect(stateOf(sin)).toBe("sinDiseno");
		const [draftGroup] = groupCards([makeCard("a", "s1", { design: makeDesign("0001", "draft") })]);
		expect(stateOf(draftGroup)).toBe("borrador");
		const [ready] = groupCards([makeCard("a", "s1", { design: makeDesign("0001", "ready") })]);
		expect(stateOf(ready)).toBe("listo");
	});

	it("manda la primera copia del grupo", () => {
		const [g] = groupCards([
			makeCard("a", "s1"),
			makeCard("b", "s1", { design: makeDesign("0001", "ready") }),
		]);
		expect(stateOf(g)).toBe("sinDiseno");
	});

	it("un grupo sin cartas (no debería pasar) no revienta", () => {
		expect(stateOf({ clave: "s:x", scryfallId: "x", vinculada: true, cartas: [] })).toBe(
			"sinDiseno",
		);
	});
});

describe("antesDe", () => {
	it("una carta sin diseño se describe a sí misma", () => {
		const c = makeCard("a", "s1");
		expect(beforeDesignOf(c)).toEqual({
			source: c.source,
			front: c.front,
			back: c.back,
			edits: c.edits,
		});
	});

	it("sin imagen, `front` queda sin poner (no `null`)", () => {
		const c = makeCard("a", "s1", { front: null });
		expect(beforeDesignOf(c).front).toBeUndefined();
	});

	it("una carta ya diseñada guarda el «antes» original, no el diseño", () => {
		const original = beforeDesignOf(makeCard("a", "s1", { front: img("b") }));
		const c = makeCard("a", "s1", {
			front: img("d"),
			design: makeDesign("0001", "draft", original),
		});
		expect(beforeDesignOf(c)).toBe(original);
	});
});

describe("numerosUsados", () => {
	it("recoge los números de las cartas diseñadas, en orden y con repetidos", () => {
		const cs = [
			makeCard("a", "s1", { design: makeDesign("0002") }),
			makeCard("b", "s2"),
			makeCard("c", "s3", { design: makeDesign("T001") }),
			makeCard("d", "s1", { design: makeDesign("0002") }),
		];
		expect(usedNumbers(cs)).toEqual(["0002", "T001", "0002"]);
	});

	it("salta los números vacíos", () => {
		expect(usedNumbers([makeCard("a", "s1", { design: makeDesign("") })])).toEqual([]);
	});
});

describe("aplicarAlDeck", () => {
	const makeFresh = (id: string) =>
		makeCard(id, "s1", {
			front: img("e"),
			meta: { ...makeCard("x", "s1").meta, name: "diseñada" },
			design: makeDesign("0007", "ready", beforeDesignOf(makeCard(id, "s1"))),
		});

	it("«todas las copias»: cambia las del grupo y deja las demás tal cual", () => {
		const a = makeCard("a", "s1");
		const b = makeCard("b", "s1", { locked: true, front: img("b") });
		const another = makeCard("o", "s2");
		const cs = [a, another, b];
		const [g] = groupCards(cs);
		const created = makeFresh("a");
		const r = applyToDeck(cs, g, "a", created, true);
		expect(r.map((c) => c.id)).toEqual(["a", "o", "b"]);
		expect(r[0]).toBe(created);
		expect(r[1]).toBe(another);
		// La otra copia: el diseño nuevo con su id, su fijado y su propio «antes».
		expect(r[2].front).toEqual(created.front);
		expect(r[2].locked).toBe(true);
		expect(r[2].design?.footer.number).toBe("0007");
		expect(r[2].design?.before.front).toEqual(img("b"));
		expect(r[2].design?.before).not.toBe(created.design?.before);
	});

	it("«solo esta copia»: las demás del grupo no se tocan", () => {
		const a = makeCard("a", "s1");
		const b = makeCard("b", "s1");
		const [g] = groupCards([a, b]);
		const created = makeFresh("b");
		const r = applyToDeck([a, b], g, "b", created, false);
		expect(r[0]).toBe(a);
		expect(r[1]).toBe(created);
	});

	it("una copia ya diseñada conserva el «antes» de antes de su primer diseño", () => {
		const original = beforeDesignOf(makeCard("b", "s1", { front: img("c") }));
		const a = makeCard("a", "s1");
		const b = makeCard("b", "s1", {
			front: img("d"),
			design: makeDesign("0001", "draft", original),
		});
		const [g] = groupCards([a, b]);
		const r = applyToDeck([a, b], g, "a", makeFresh("a"), true);
		expect(r[1].design?.before).toBe(original);
	});

	it("si Rust devuelve la carta sin diseño, las copias quedan sin diseño", () => {
		const a = makeCard("a", "s1");
		const b = makeCard("b", "s1");
		const [g] = groupCards([a, b]);
		const { design: _removed, ...withoutDesign } = makeFresh("a");
		const r = applyToDeck([a, b], g, "a", withoutDesign, true);
		expect(r[1].design).toBeUndefined();
		expect(r[1].id).toBe("b");
	});
});

describe("conVariante", () => {
	it("pone la copia justo detrás, con el mismo diseño y marcada como variante", () => {
		const d = makeDesign("0001", "ready");
		const cs = [
			makeCard("a", "s1"),
			makeCard("b", "s2", { design: d, marca: "opcional" }),
			makeCard("c", "s3"),
		];
		const out = withVariant(cs, "b", "nueva");
		expect(out.map((c) => c.id)).toEqual(["a", "b", "nueva", "c"]);
		expect(out[2].marca).toBe("variante");
		expect(out[2].design).toEqual(d);
		expect(out[2].source).toEqual(cs[1].source);
		expect(out[2].locked).toBe(false);
		// La original no cambia.
		expect(out[1]).toBe(cs[1]);
	});

	it("la variante es del mismo grupo (sigue siendo la misma carta de Scryfall)", () => {
		const out = withVariant([makeCard("a", "s1")], "a", "v");
		expect(groupCards(out).map((g) => g.cartas.length)).toEqual([2]);
	});

	it("con un id que no está, no cambia nada", () => {
		const cs = [makeCard("a", "s1")];
		expect(withVariant(cs, "no", "v")).toEqual(cs);
	});
});

describe("quitarDiseno", () => {
	it("devuelve las cartas indicadas a como estaban", () => {
		const before = makeCard("a", "s1", { front: img("b") });
		const original = beforeDesignOf(before);
		const designed = {
			...before,
			front: img("d"),
			source: { kind: "custom" as const, scryfallId: "s1" },
			design: makeDesign("0001", "ready", original),
		};
		const [r] = removeDesign([designed], new Set(["a"]));
		expect(r.design).toBeUndefined();
		expect("design" in r).toBe(false);
		expect(r.source).toEqual(before.source);
		expect(r.front).toEqual(img("b"));
		expect(r.back).toEqual(before.back);
		expect(r.edits).toEqual(before.edits);
		expect(r.id).toBe("a");
	});

	it("una carta que no tenía imagen vuelve a `front: null`", () => {
		const original = beforeDesignOf(makeCard("a", "s1", { front: null }));
		const c = makeCard("a", "s1", { design: makeDesign("0001", "ready", original) });
		expect(removeDesign([c], new Set(["a"]))[0].front).toBeNull();
	});

	it("no toca las que no están en la lista ni las que no tienen diseño", () => {
		const a = makeCard("a", "s1", { design: makeDesign("0001") });
		const b = makeCard("b", "s1");
		const r = removeDesign([a, b], new Set(["b"]));
		expect(r[0]).toBe(a);
		expect(r[1]).toBe(b);
	});
});

describe("vecina", () => {
	const gs = groupCards([
		makeCard("a1", "A"),
		makeCard("a2", "A"),
		makeCard("b1", "B"),
		makeCard("c1", "C"),
	]);

	it("sin copias salta de carta en carta, desde cualquier copia, y da la vuelta", () => {
		expect(neighbor(gs, "a1", 1, false)).toBe("b1");
		expect(neighbor(gs, "a2", 1, false)).toBe("b1");
		expect(neighbor(gs, "c1", 1, false)).toBe("a1");
		expect(neighbor(gs, "a2", -1, false)).toBe("c1");
	});

	it("con copias pasa por cada copia en el orden del deck", () => {
		expect(neighbor(gs, "a1", 1, true)).toBe("a2");
		expect(neighbor(gs, "a2", 1, true)).toBe("b1");
		expect(neighbor(gs, "b1", -1, true)).toBe("a2");
		expect(neighbor(gs, "a1", -1, true)).toBe("c1");
	});

	it("sin carta de partida, la primera o la última; sin cartas, nada", () => {
		expect(neighbor(gs, null, 1, true)).toBe("a1");
		expect(neighbor(gs, null, -1, true)).toBe("c1");
		expect(neighbor([], "a1", 1, true)).toBeNull();
	});
});
