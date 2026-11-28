import { describe, expect, it } from "vitest";
import type { CardView } from "@/bindings/CardView";
import { filterCards, topAfterTaking } from "../dialogs/search";

function card(id: number, name: string, kind: string, colors: string[]): CardView {
	return {
		id,
		origen: {
			cartaDeck: "",
			nombre: name,
			caras: [],
			dorso: { tipo: "generica" },
			scryfallId: null,
			info: {
				tipo: kind,
				cmcDecimas: 0,
				coste: null,
				colores: colors,
				esTierra: kind.includes("Land"),
				esCriatura: kind.includes("Creature"),
				esLegendaria: false,
				fuerza: null,
				resistencia: null,
				lealtad: null,
				palabrasClave: [],
				funciones: [],
				bonoFijo: null,
				esComandante: false,
			},
		},
	} as unknown as CardView;
}

const cards = [
	card(1, "Forest", "Basic Land — Forest", []),
	card(2, "Llanowar Elves", "Creature — Elf Druid", ["G"]),
	card(3, "Lightning Bolt", "Instant", ["R"]),
	card(4, "Sol Ring", "Artifact", []),
];

describe("buscador de la biblioteca", () => {
	it("por nombre o tipo, sin mayúsculas", () => {
		expect(filterCards(cards, { texto: "bolt", tipo: "todo", color: "" }).map((c) => c.id)).toEqual(
			[3],
		);
		expect(filterCards(cards, { texto: "elf", tipo: "todo", color: "" }).map((c) => c.id)).toEqual([
			2,
		]);
	});
	it("por tipo y color", () => {
		expect(filterCards(cards, { texto: "", tipo: "tierra", color: "" }).map((c) => c.id)).toEqual([
			1,
		]);
		expect(filterCards(cards, { texto: "", tipo: "noTierra", color: "" }).map((c) => c.id)).toEqual(
			[2, 3, 4],
		);
		expect(filterCards(cards, { texto: "", tipo: "todo", color: "G" }).map((c) => c.id)).toEqual([
			2,
		]);
		expect(filterCards(cards, { texto: "", tipo: "todo", color: "C" }).map((c) => c.id)).toEqual([
			1, 4,
		]);
	});
	it("las boca abajo que no se conocen no salen", () => {
		const hidden = { ...cards[0], origen: null } as unknown as CardView;
		expect(filterCards([hidden], { texto: "", tipo: "todo", color: "" })).toEqual([]);
	});
});

describe("arribaTrasSacar", () => {
	it("lo que se pone arriba se apunta en orden y la última queda arriba del todo", () => {
		let a = topAfterTaking([], 4, "biblioteca");
		a = topAfterTaking(a, 9, "biblioteca");
		expect(a).toEqual([4, 9]);
	});

	it("ponerla otra vez arriba la deja la última, sin repetirla", () => {
		expect(topAfterTaking([4, 9], 4, "biblioteca")).toEqual([9, 4]);
	});

	it("lo que se manda a otra zona ya no se vuelve a poner arriba", () => {
		expect(topAfterTaking([4, 9], 4, "mano")).toEqual([9]);
		expect(topAfterTaking([4, 9], 7, "cementerio")).toEqual([4, 9]);
	});
});
