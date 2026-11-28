import { describe, expect, it } from "vitest";
import { tapOpensMenu } from "../touch-menu";

const base = {
	tactil: true,
	estabaSeleccionada: true,
	hueco: false,
	modificador: false,
	toques: 1,
};

describe("tapOpensMenu", () => {
	it("a tap on the selected slot opens the menu", () => {
		expect(tapOpensMenu(base)).toBe(true);
	});

	it("the first tap only selects", () => {
		expect(tapOpensMenu({ ...base, estabaSeleccionada: false })).toBe(false);
	});

	it("with a mouse nothing changes", () => {
		expect(tapOpensMenu({ ...base, tactil: false })).toBe(false);
	});

	it("an empty slot opens “Add card”, not the menu", () => {
		expect(tapOpensMenu({ ...base, hueco: true })).toBe(false);
	});

	it("the second tap of a double tap opens the editor, not the menu", () => {
		expect(tapOpensMenu({ ...base, toques: 2 })).toBe(false);
	});

	it("with Ctrl or Shift it is a multiple selection", () => {
		expect(tapOpensMenu({ ...base, modificador: true })).toBe(false);
	});
});
