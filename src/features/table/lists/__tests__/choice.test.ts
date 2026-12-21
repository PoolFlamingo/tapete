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
	name: name,
	kind: null,
	colorIdentity: [],
	canBeCommander: false,
	withPartner: false,
	unlimited: false,
	image: null,
	mark: null,
	...changes,
});

const all = [
	card("k1", "Kruphix", { canBeCommander: true }),
	card("k2", "Kruphix", { canBeCommander: true, mark: "variant" }),
	card("o1", "Opt"),
	card("o2", "Opt", { mark: "variant" }),
	card("f1", "Forest", { unlimited: true }),
	card("f2", "Forest", { unlimited: true }),
	card("x", "Brainstorm", { mark: "optional" }),
];

describe("choosing a game list", () => {
	it("by default, the unmarked copies", () => {
		expect(defaultChoice(all)).toEqual({ commanders: [], cards: ["k1", "o1", "f1", "f2"] });
	});

	it("in singleton, one variant removes the other; basics do not", () => {
		let e = defaultChoice(all);
		e = toggleCard(e, all[3], all, true);
		expect(e.cards).toEqual(["k1", "f1", "f2", "o2"]);
		e = toggleCard(e, all[3], all, true);
		expect(e.cards).not.toContain("o2");
		const without = toggleCard({ commanders: [], cards: ["o1"] }, all[3], all, false);
		expect(without.cards).toEqual(["o1", "o2"]);
		expect(toggleCard(e, all[5], all, true).cards).toContain("f1");
	});

	it("the commander is a specific variant and leaves the other cards", () => {
		let e = defaultChoice(all);
		e = toggleCommander(e, all[1], all);
		expect(e.commanders).toEqual(["k2"]);
		expect(e.cards).not.toContain("k1");
		expect(countCards(e)).toBe(4);
		// Another variant of the same commander replaces it.
		e = toggleCommander(e, all[0], all);
		expect(e.commanders).toEqual(["k1"]);
		// Choosing it as a card removes it as commander.
		expect(toggleCard(e, all[1], all, true).commanders).toEqual([]);
	});

	it("as many commanders as wanted, one variant of each", () => {
		const turtles = ["Leonardo", "Donatello", "Raphael", "Michelangelo"].map((n) =>
			card(n, n, { canBeCommander: true, withPartner: true }),
		);
		const deck = [...all, ...turtles];
		let e = defaultChoice(deck);
		for (const c of [...turtles, all[1], all[0]]) e = toggleCommander(e, c, deck);
		expect(e.commanders).toEqual([...turtles.map((c) => c.id), "k1"]);
		expect(e.cards.some((id) => e.commanders.includes(id))).toBe(false);
		e = toggleCommander(e, turtles[1], deck);
		expect(e.commanders).toEqual(["Leonardo", "Raphael", "Michelangelo", "k1"]);
	});

	it("basics are chosen by number", () => {
		const forests = all.filter((c) => c.name === "Forest");
		const e = withCopies({ commanders: [], cards: ["o1", "f2"] }, forests, 1);
		expect(e.cards).toEqual(["o1", "f1"]);
		expect(withCopies(e, forests, 9).cards).toEqual(["o1", "f1", "f2"]);
		expect(withCopies(e, forests, -1).cards).toEqual(["o1"]);
	});

	it("which warnings prevent playing", () => {
		expect(blocksStart({ type: "noCommander" })).toBe(true);
		expect(blocksStart({ type: "tooManyCommanders" })).toBe(false);
		expect(blocksStart({ type: "outsideColorIdentity", name: "Shock" })).toBe(false);
	});
});
