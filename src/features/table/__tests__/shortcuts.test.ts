import { describe, expect, it } from "vitest";
import { keyOf, SHORTCUTS, shortcutFor } from "../shortcuts";

describe("atajos de la mesa", () => {
	it("ninguna tecla se repite en el mismo contexto", () => {
		const seenKeys = new Set<string>();
		for (const a of SHORTCUTS) {
			const k = `${a.contexto}|${a.tecla}`;
			expect(seenKeys.has(k), k).toBe(false);
			seenKeys.add(k);
		}
	});

	it("la tecla de un evento se escribe como en la tabla", () => {
		expect(keyOf({ key: "T", ctrlKey: false, metaKey: false, shiftKey: false })).toBe("t");
		expect(keyOf({ key: "E", ctrlKey: false, metaKey: false, shiftKey: true })).toBe("Mayús+E");
		expect(keyOf({ key: "z", ctrlKey: true, metaKey: false, shiftKey: false })).toBe("Ctrl+z");
		expect(keyOf({ key: "Escape", ctrlKey: false, metaKey: false, shiftKey: false })).toBe(
			"Escape",
		);
	});

	it("la carta gana a la biblioteca y la biblioteca a la mesa", () => {
		expect(shortcutFor("t", 3, false)).not.toBeNull();
		expect(shortcutFor("d", null, true)).not.toBeNull();
		expect(shortcutFor("u", null, false)).not.toBeNull();
		expect(shortcutFor("q", null, false)).toBeNull();
		expect(shortcutFor("5", null, true)).not.toBeNull();
		expect(shortcutFor("5", null, false)).toBeNull();
	});
});
