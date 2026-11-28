import { describe, expect, it } from "vitest";
import { insertAtCursor } from "../insert";
import { pickerLanguage } from "../language";

describe("meter un emoji donde está el cursor", () => {
	it("en medio, con el cursor suelto", () => {
		expect(insertAtCursor("holamundo", 4, 4, "👋")).toEqual({ texto: "hola👋mundo", cursor: 6 });
	});
	it("sustituye lo seleccionado", () => {
		expect(insertAtCursor("hola mundo", 5, 10, "🌍")).toEqual({ texto: "hola 🌍", cursor: 7 });
	});
	it("sin cursor conocido, al final", () => {
		expect(insertAtCursor("hola", null, null, "!")).toEqual({ texto: "hola!", cursor: 5 });
	});
	it("posiciones fuera de rango se recortan", () => {
		expect(insertAtCursor("ab", 9, 1, "x")).toEqual({ texto: "abx", cursor: 3 });
		expect(insertAtCursor("ab", -3, -1, "x")).toEqual({ texto: "xab", cursor: 1 });
	});
	it("si no cabe, no cambia nada (ni medio emoji)", () => {
		expect(insertAtCursor("abc", 3, 3, "👍", 4)).toBeNull();
		expect(insertAtCursor("abc", 3, 3, "👍", 5)).toEqual({ texto: "abc👍", cursor: 5 });
		// Sustituir una selección deja sitio.
		expect(insertAtCursor("abcd", 0, 2, "👍", 4)).toEqual({ texto: "👍cd", cursor: 2 });
	});
});

describe("el idioma del selector", () => {
	it("los que trae emoji-mart van tal cual", () => {
		expect(pickerLanguage("es")).toBe("es");
		expect(pickerLanguage("uk")).toBe("uk");
		expect(pickerLanguage("ja")).toBe("ja");
	});
	it("los dos chinos usan el suyo y el rumano, que no está, va en inglés", () => {
		expect(pickerLanguage("zhs")).toBe("zh");
		expect(pickerLanguage("zht")).toBe("zh");
		expect(pickerLanguage("ro")).toBe("en");
	});
});
