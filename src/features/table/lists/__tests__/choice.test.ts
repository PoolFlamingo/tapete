import { describe, expect, it } from "vitest";
import type { ListCard } from "@/bindings/ListCard";
import {
	blocksStart,
	countCards,
	defaultChoice,
	toggleCard,
	toggleCommander,
	withCopies,
} from "../choice";

const card = (id: string, name: string, changes: Partial<ListCard> = {}): ListCard => ({
	id,
	nombre: name,
	tipo: null,
	identidad: [],
	puedeSerComandante: false,
	conPareja: false,
	sinLimite: false,
	imagen: null,
	marca: null,
	...changes,
});

const all = [
	card("k1", "Kruphix", { puedeSerComandante: true }),
	card("k2", "Kruphix", { puedeSerComandante: true, marca: "variante" }),
	card("o1", "Opt"),
	card("o2", "Opt", { marca: "variante" }),
	card("f1", "Forest", { sinLimite: true }),
	card("f2", "Forest", { sinLimite: true }),
	card("x", "Brainstorm", { marca: "opcional" }),
];

describe("choosing a game list", () => {
	it("by default, the unmarked copies", () => {
		expect(defaultChoice(all)).toEqual({ comandantes: [], cartas: ["k1", "o1", "f1", "f2"] });
	});

	it("in singleton, one variant removes the other; basics do not", () => {
		let e = defaultChoice(all);
		e = toggleCard(e, all[3], all, true);
		expect(e.cartas).toEqual(["k1", "f1", "f2", "o2"]);
		e = toggleCard(e, all[3], all, true);
		expect(e.cartas).not.toContain("o2");
		const without = toggleCard({ comandantes: [], cartas: ["o1"] }, all[3], all, false);
		expect(without.cartas).toEqual(["o1", "o2"]);
		expect(toggleCard(e, all[5], all, true).cartas).toContain("f1");
	});

	it("the commander is a specific variant and leaves the other cards", () => {
		let e = defaultChoice(all);
		e = toggleCommander(e, all[1], all);
		expect(e.comandantes).toEqual(["k2"]);
		expect(e.cartas).not.toContain("k1");
		expect(countCards(e)).toBe(4);
		// Another variant of the same commander replaces it.
		e = toggleCommander(e, all[0], all);
		expect(e.comandantes).toEqual(["k1"]);
		// Choosing it as a card removes it as commander.
		expect(toggleCard(e, all[1], all, true).comandantes).toEqual([]);
	});

	it("basics are chosen by number", () => {
		const forests = all.filter((c) => c.nombre === "Forest");
		const e = withCopies({ comandantes: [], cartas: ["o1", "f2"] }, forests, 1);
		expect(e.cartas).toEqual(["o1", "f1"]);
		expect(withCopies(e, forests, 9).cartas).toEqual(["o1", "f1", "f2"]);
		expect(withCopies(e, forests, -1).cartas).toEqual(["o1"]);
	});

	it("which warnings prevent playing", () => {
		expect(blocksStart({ tipo: "sinComandante" })).toBe(true);
		expect(blocksStart({ tipo: "fueraDeIdentidad", nombre: "Shock" })).toBe(false);
	});
});
