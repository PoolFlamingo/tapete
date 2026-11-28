import { describe, expect, it } from "vitest";
import type { PackStyle } from "@/bindings/PackStyle";
import { chooseStyle, ownStylesOf, styleOptions, styleValue } from "../styles";

const own: PackStyle[] = [
	{ id: "tarot", nombres: { es: "Tarot", en: "Tarot card" }, base: "classic", variantes: [] },
	{ id: "planeta", nombres: { es: "Planeta", fr: "Planète" }, base: "borderless", variantes: [] },
];
const t = (s: string) => s;

describe("estilos propios del pack", () => {
	it("los de serie y los del pack en el mismo selector", () => {
		const o = styleOptions(t, "en", own);
		expect(o.map((x) => x.valor)).toEqual([
			"borderless",
			"extended",
			"classic",
			"fullArt",
			"pack:tarot",
			"pack:planeta",
		]);
		expect(o[4].etiqueta).toBe("Tarot card");
		// Cada idioma el suyo; sin él, el inglés; sin inglés, el id.
		expect(styleOptions(t, "fr", own)[5].etiqueta).toBe("Planète");
		expect(styleOptions(t, "de", own)[4].etiqueta).toBe("Tarot card");
		expect(styleOptions(t, "de", own)[5].etiqueta).toBe("planeta");
		// Uno que el pack ya no tiene sigue a la vista.
		expect(styleOptions(t, "es", [], "pack:vale").at(-1)?.valor).toBe("pack:vale");
	});

	it("elegir uno propio guarda su base; uno de serie lo quita", () => {
		expect(chooseStyle("pack:planeta", own, "classic")).toEqual({
			style: "borderless",
			estiloPack: "planeta",
		});
		expect(chooseStyle("extended", own, "classic")).toEqual({
			style: "extended",
			estiloPack: undefined,
		});
		expect(styleValue("classic", "tarot")).toBe("pack:tarot");
		expect(styleValue("classic", null)).toBe("classic");
		expect(ownStylesOf([], "x")).toEqual([]);
	});
});
