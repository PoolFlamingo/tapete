import { describe, expect, it } from "vitest";
import { commandersOf, isLethal, maxDamage, safeDelta, taxOf } from "../commander-damage";

const card = (id: number, owner: number, name: string, commander: boolean) =>
	({
		id,
		dueno: owner,
		origen: { nombre: name, info: { esComandante: commander } },
	}) as never;

describe("commandersOf", () => {
	it("only the commanders, by owner and then by card", () => {
		const cs = commandersOf({
			5: card(5, 1, "B", true),
			2: card(2, 1, "Socio", true),
			3: card(3, 0, "A", true),
			4: card(4, 0, "Isla", false),
			7: { id: 7, dueno: 0, origen: null } as never,
		});
		expect(cs.map((c) => c.nombre)).toEqual(["A", "Socio", "B"]);
	});
});

describe("safeDelta", () => {
	it("does not let you remove more than there is", () => {
		expect(safeDelta(3, -5)).toBe(-3);
		expect(safeDelta(3, -1)).toBe(-1);
		expect(safeDelta(0, -1)).toBe(0);
	});
	it("adding has no cap", () => {
		expect(safeDelta(20, 5)).toBe(5);
	});
});

describe("lethal damage", () => {
	it("counts the highest from a single commander, not the sum", () => {
		const j = { danoComandante: { 1: 12, 2: 12 } };
		expect(maxDamage(j)).toBe(12);
		expect(isLethal(j, 21)).toBe(false);
		expect(isLethal({ danoComandante: { 1: 21 } }, 21)).toBe(true);
		expect(maxDamage({ danoComandante: {} })).toBe(0);
	});
});

describe("taxOf", () => {
	it("2 for each cast", () => {
		expect(taxOf({ lanzamientos: { 9: 3 }, sinCosteExtra: [] }, 9)).toBe(6);
		expect(taxOf({ lanzamientos: {}, sinCosteExtra: [] }, 9)).toBe(0);
	});
	it("no tax if the commander does not carry it", () => {
		expect(taxOf({ lanzamientos: { 9: 3 }, sinCosteExtra: [9] }, 9)).toBe(0);
	});
	it("with no owner, nothing", () => {
		expect(taxOf(undefined, 9)).toBe(0);
	});
});
