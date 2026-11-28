import { describe, expect, it } from "vitest";
import type { PackStyle } from "@/bindings/PackStyle";
import { chooseStyle, findOwnStyle, ownStylesOf, styleOptions, styleValue } from "../styles";

const style = (
	id: string,
	names: PackStyle["names"],
	base: PackStyle["base"],
	otherIds: string[] = [],
): PackStyle => ({ id, otherIds, names, base, variants: [] });
const own: PackStyle[] = [
	style("tarot", { es: "Tarot", en: "Tarot card" }, "classic"),
	style("planet", { es: "Planeta", fr: "Planète" }, "borderless", ["planeta"]),
];
const t = (s: string) => s;

describe("the pack's own styles", () => {
	it("built-in ones and the pack's in the same selector", () => {
		const o = styleOptions(t, "en", own);
		expect(o.map((x) => x.value)).toEqual([
			"borderless",
			"extended",
			"classic",
			"fullArt",
			"pack:tarot",
			"pack:planet",
		]);
		expect(o[4].label).toBe("Tarot card");
		// Each language its own; without it, English; without English, the id.
		expect(styleOptions(t, "fr", own)[5].label).toBe("Planète");
		expect(styleOptions(t, "de", own)[4].label).toBe("Tarot card");
		expect(styleOptions(t, "de", own)[5].label).toBe("planet");
		// One the pack no longer has stays visible.
		expect(styleOptions(t, "es", [], "pack:vale").at(-1)?.value).toBe("pack:vale");
	});

	it("picking its own one stores its base; a built-in one removes it", () => {
		expect(chooseStyle("pack:planet", own, "classic")).toEqual({
			style: "borderless",
			packStyle: "planet",
		});
		expect(chooseStyle("extended", own, "classic")).toEqual({
			style: "extended",
			packStyle: undefined,
		});
		expect(styleValue("classic", "tarot")).toBe("pack:tarot");
		expect(styleValue("classic", null)).toBe("classic");
		expect(ownStylesOf([], "x")).toEqual([]);
	});

	it("a card with the other id of a renamed style shows it selected", () => {
		const pack = {
			id: "balatro",
			name: "Balatro",
			imported: true,
			styles: [],
			packStyles: own,
			substitutes: {},
			origin: null,
		};
		expect(styleValue("borderless", "planeta", pack)).toBe("pack:planet");
		expect(findOwnStyle(own, "planeta")?.id).toBe("planet");
		expect(findOwnStyle(own, "vale")).toBeUndefined();
	});
});
