import { describe, expect, it } from "vitest";
import {
	adjust,
	group,
	hasSideboardChange,
	idsFor,
	isValidSideboarding,
	NO_SIDEBOARDING,
	total,
} from "../matches";

const card = (id: string, name: string) => ({ id, nombre: name });

describe("agrupar", () => {
	it("junta las copias por nombre y guarda el orden", () => {
		const g = group([card("a", "Bosque"), card("b", "Isla"), card("c", "Bosque")]);
		expect(g).toEqual([
			{ nombre: "Bosque", ids: ["a", "c"] },
			{ nombre: "Isla", ids: ["b"] },
		]);
	});
	it("sin cartas, nada", () => {
		expect(group([])).toEqual([]);
	});
});

describe("ajustar", () => {
	it("sube y baja sin salirse de 0 a max", () => {
		let c = adjust({}, "Bosque", 1, 3);
		c = adjust(c, "Bosque", 1, 3);
		expect(c).toEqual({ Bosque: 2 });
		expect(adjust(c, "Bosque", 5, 3)).toEqual({ Bosque: 3 });
		expect(adjust(c, "Bosque", -9, 3)).toEqual({});
	});
	it("no toca las demás", () => {
		expect(adjust({ Isla: 1 }, "Bosque", 1, 4)).toEqual({ Isla: 1, Bosque: 1 });
	});
});

describe("idsDe", () => {
	const groups = group([card("a", "Bosque"), card("c", "Bosque"), card("b", "Isla")]);
	it("coge las primeras copias de cada grupo", () => {
		expect(idsFor(groups, { Bosque: 1, Isla: 1 })).toEqual(["a", "b"]);
		expect(idsFor(groups, { Bosque: 2 })).toEqual(["a", "c"]);
	});
	it("no inventa copias que no hay", () => {
		expect(idsFor(groups, { Isla: 5 })).toEqual(["b"]);
		expect(idsFor(groups, { Otra: 2 })).toEqual([]);
	});
});

describe("cambioValido", () => {
	it("hacen falta las mismas cartas dentro que fuera", () => {
		expect(isValidSideboarding(NO_SIDEBOARDING)).toBe(true);
		expect(isValidSideboarding({ sale: { A: 2 }, entra: { B: 1, C: 1 } })).toBe(true);
		expect(isValidSideboarding({ sale: { A: 2 }, entra: { B: 1 } })).toBe(false);
	});
	it("dice si hay algo que cambiar", () => {
		expect(hasSideboardChange(NO_SIDEBOARDING)).toBe(false);
		expect(hasSideboardChange({ sale: { A: 1 }, entra: {} })).toBe(true);
		expect(total({ A: 2, B: 3 })).toBe(5);
	});
});
