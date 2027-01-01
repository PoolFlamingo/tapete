import { describe, expect, it } from "vitest";
import {
	MAX_CUSTOM,
	rememberCustom,
	shortLabel,
	toggleFavorite,
	typedAbility,
	typedKind,
} from "../counters";

// A translating `t()`: the catalog name differs from the kind once translated.
const t = (s: string) => (s === "Shield" ? "Escudo" : s);

describe("custom and favorite counters", () => {
	it("only remembers the ones that are not in the catalog", () => {
		expect(rememberCustom([], "+1/+1")).toEqual([]);
		expect(rememberCustom([], "shield")).toEqual([]);
		expect(rememberCustom([], "+2/+2")).toEqual([]);
		expect(rememberCustom([], "Ánimo")).toEqual(["Ánimo"]);
	});

	it("remembers them without the temporary prefix and the latest goes first, without repeats", () => {
		const a = rememberCustom([], "~Ánimo");
		expect(a).toEqual(["Ánimo"]);
		const b = rememberCustom(a, "Calma");
		expect(b).toEqual(["Calma", "Ánimo"]);
		expect(rememberCustom(b, "ánimo")).toEqual(["ánimo", "Calma"]);
	});

	it("does not go past the cap", () => {
		let l: string[] = [];
		for (let i = 0; i < MAX_CUSTOM + 5; i++) l = rememberCustom(l, `c${i}`);
		expect(l).toHaveLength(MAX_CUSTOM);
		expect(l[0]).toBe(`c${MAX_CUSTOM + 4}`);
	});

	it("an ability written as a text is that ability, in either language", () => {
		const es = (x: string) => (x === "Defender" ? "Defensor" : x);
		expect(typedAbility(" defensor ", es)).toBe("Defender");
		expect(typedAbility("Can't be blocked", es)).toBe("Can't be blocked");
		expect(typedAbility("Protection from white", es)).toBe("Protection from white");
		// A tag with the name of a colour, or any other text, is only a tag.
		for (const x of ["white", "Elegida", ""]) expect(typedAbility(x, es)).toBeNull();
	});

	it("typed text that matches the catalog is that kind", () => {
		expect(typedKind("  escudo ", t)).toBe("shield");
		expect(typedKind("SHIELD", t)).toBe("shield");
		expect(typedKind("Ánimo", t)).toBe("Ánimo");
		expect(typedKind("   ", t)).toBe("");
		// Keywords are not counters: a typed "flying" is a custom one.
		expect(typedKind("flying", t)).toBe("flying");
	});

	it("toggles favorites without the temporary prefix", () => {
		const a = toggleFavorite([], "~+1/+1");
		expect(a).toEqual(["+1/+1"]);
		expect(toggleFavorite(a, "+1/+1")).toEqual([]);
	});

	it("writes the badge with the name in the language, whole if it is short", () => {
		expect(shortLabel("Lealtad")).toBe("LEALTAD");
		expect(shortLabel("Insuflar miedo")).toBe("INSUFL.");
		expect(shortLabel("Carga de vida")).toBe("CARGA.");
		expect(shortLabel("+1/+1")).toBe("+1/+1");
		// On a small card, three letters; a power and toughness one is never cut.
		expect(shortLabel("Veneno", 3)).toBe("VEN.");
		expect(shortLabel("+1/+1", 3)).toBe("+1/+1");
	});
});
