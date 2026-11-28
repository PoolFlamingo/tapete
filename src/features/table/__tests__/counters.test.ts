import { describe, expect, it } from "vitest";
import { MAX_CUSTOM, rememberCustom, toggleFavorite, typedKind } from "../counters";

// A translating `t()`: the catalog name differs from the kind once translated.
const t = (s: string) => (s === "Shield" ? "Escudo" : s);

describe("contadores propios y favoritos", () => {
	it("solo recuerda los que no son del catálogo", () => {
		expect(rememberCustom([], "+1/+1")).toEqual([]);
		expect(rememberCustom([], "shield")).toEqual([]);
		expect(rememberCustom([], "+2/+2")).toEqual([]);
		expect(rememberCustom([], "Ánimo")).toEqual(["Ánimo"]);
	});

	it("los recuerda sin el prefijo de temporal y el último va primero, sin repetirse", () => {
		const a = rememberCustom([], "~Ánimo");
		expect(a).toEqual(["Ánimo"]);
		const b = rememberCustom(a, "Calma");
		expect(b).toEqual(["Calma", "Ánimo"]);
		expect(rememberCustom(b, "ánimo")).toEqual(["ánimo", "Calma"]);
	});

	it("no pasa del tope", () => {
		let l: string[] = [];
		for (let i = 0; i < MAX_CUSTOM + 5; i++) l = rememberCustom(l, `c${i}`);
		expect(l).toHaveLength(MAX_CUSTOM);
		expect(l[0]).toBe(`c${MAX_CUSTOM + 4}`);
	});

	it("lo escrito que coincide con el catálogo es ese tipo", () => {
		expect(typedKind("  escudo ", t)).toBe("shield");
		expect(typedKind("SHIELD", t)).toBe("shield");
		expect(typedKind("Ánimo", t)).toBe("Ánimo");
		expect(typedKind("   ", t)).toBe("");
		// Las palabras clave no son contadores: «flying» escrito es uno propio.
		expect(typedKind("flying", t)).toBe("flying");
	});

	it("alterna favoritos sin el prefijo de temporal", () => {
		const a = toggleFavorite([], "~+1/+1");
		expect(a).toEqual(["+1/+1"]);
		expect(toggleFavorite(a, "+1/+1")).toEqual([]);
	});
});
