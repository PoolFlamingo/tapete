import { describe, expect, it } from "vitest";
import type { DeckDetails } from "@/bindings/DeckDetails";
import type { DeckSummary } from "@/bindings/DeckSummary";
import type { Tag } from "@/bindings/Tag";
import {
	clickIntent,
	countDecks,
	type DetailsById,
	deckLanguages,
	EMPTY_FILTERS,
	enterSelection,
	filterDecks,
	groupDecks,
	hasFilters,
	normalize,
	sortDecks,
	updateSelection,
} from "../organize";

function makeDeck(id: string, c: Partial<DeckSummary> = {}): DeckSummary {
	return {
		id,
		name: id,
		cardCount: 100,
		createdAt: 1,
		updatedAt: 1,
		openedAt: null,
		thumbnail: null,
		coverName: null,
		coverCardId: null,
		pinned: false,
		notes: "",
		langOverride: null,
		kindOverride: null,
		tags: [],
		...c,
	};
}

function det(id: string, c: Partial<DeckDetails> = {}): DeckDetails {
	return {
		id,
		kind: "commander",
		colorIdentity: [],
		deckSize: 100,
		lands: 36,
		tokens: 0,
		unknown: 0,
		averageCmc: 3,
		priceEur: null,
		priceUsd: null,
		designed: 0,
		designedReady: 0,
		custom: 0,
		customLinked: 0,
		dfc: 0,
		langs: ["en"],
		legalFormats: [],
		bracket: null,
		cardNames: [],
		...c,
	};
}

const tags: Tag[] = [
	{ id: "es", name: "Español", color: "red", icon: null },
	{ id: "tor", name: "Torneo", color: "blue", icon: null },
];

const decks = [
	makeDeck("milim", {
		name: "ES Milim Defensores",
		tags: ["es", "tor"],
		pinned: true,
		updatedAt: 5,
		notes: "Para el viernes",
	}),
	makeDeck("rimuru", { name: "EN Rimuru", tags: ["tor"], updatedAt: 9 }),
	makeDeck("shion", {
		name: "ES Shion",
		tags: ["es"],
		updatedAt: 3,
		coverName: "Shion, la Tirana Oni",
	}),
	makeDeck("coliseo", { name: "Coliseo", updatedAt: 7 }),
];
const d: DetailsById = {
	milim: det("milim", {
		colorIdentity: ["W", "U"],
		priceEur: 120,
		cardNames: ["Sol Ring", "Wall of Omens"],
		langs: ["es"],
		legalFormats: ["commander"],
	}),
	rimuru: det("rimuru", { colorIdentity: ["U", "R"], priceEur: 80, designed: 3 }),
	shion: det("shion", { colorIdentity: ["R"], kind: "limited", langs: ["es"], custom: 2 }),
	// “coliseo” with no details yet.
};

describe("filter", () => {
	const ids = (f: Partial<typeof EMPTY_FILTERS>) =>
		filterDecks(decks, d, tags, { ...EMPTY_FILTERS, ...f }).map((x) => x.id);

	it("without filters, all of them", () => {
		expect(ids({})).toEqual(["milim", "rimuru", "shion", "coliseo"]);
		expect(hasFilters(EMPTY_FILTERS)).toBe(false);
	});

	it("the text searches name, cover, notes, tags and cards, ignoring accents", () => {
		expect(ids({ texto: "milim" })).toEqual(["milim"]);
		expect(ids({ texto: "tirana" })).toEqual(["shion"]);
		expect(ids({ texto: "viernes" })).toEqual(["milim"]);
		expect(ids({ texto: "espanol" })).toEqual(["milim", "shion"]);
		expect(ids({ texto: "sol ring" })).toEqual(["milim"]);
		expect(ids({ texto: "es torneo" })).toEqual(["milim"]);
	});

	it("tags: any or all, untagged and favorites", () => {
		expect(ids({ etiquetas: ["es", "tor"] })).toEqual(["milim", "rimuru", "shion"]);
		expect(ids({ etiquetas: ["es", "tor"], todasLasEtiquetas: true })).toEqual(["milim"]);
		expect(ids({ sinEtiqueta: true })).toEqual(["coliseo"]);
		expect(ids({ favoritos: true })).toEqual(["milim"]);
	});

	it("colors: includes them, exactly them or within them; without details it does not pass", () => {
		expect(ids({ colores: ["U"] })).toEqual(["milim", "rimuru"]);
		expect(ids({ colores: ["U", "R"], modoColor: "exacto" })).toEqual(["rimuru"]);
		expect(ids({ colores: ["U", "R"], modoColor: "dentro" })).toEqual(["rimuru", "shion"]);
		expect(ids({ colores: ["C"] })).toEqual([]);
	});

	it("kind, format, language, designs and custom cards", () => {
		expect(ids({ clases: ["limited"] })).toEqual(["shion"]);
		expect(ids({ formato: "commander" })).toEqual(["milim"]);
		expect(ids({ idioma: "es" })).toEqual(["milim", "shion"]);
		expect(ids({ conDisenos: true })).toEqual(["rimuru"]);
		expect(ids({ conPropias: true })).toEqual(["shion"]);
	});

	it("the language chosen by hand wins over the computed one", () => {
		const used = decks.map((x) => (x.id === "rimuru" ? { ...x, langOverride: "es" } : x));
		const f = { ...EMPTY_FILTERS, idioma: "es" };
		expect(filterDecks(used, d, tags, f).map((x) => x.id)).toEqual(["milim", "rimuru", "shion"]);
		const en = { ...EMPTY_FILTERS, idioma: "en" };
		expect(filterDecks(used, d, tags, en).map((x) => x.id)).toEqual([]);
		expect(deckLanguages(used[1], d.rimuru)).toEqual(["es"]);
		expect(deckLanguages(decks[1], d.rimuru)).toEqual(["en"]);
		expect(deckLanguages(decks[3], undefined)).toEqual([]);
	});
});

describe("sort", () => {
	const ids = (
		...a: Parameters<typeof sortDecks> extends [unknown, unknown, ...infer R] ? R : never
	) => sortDecks(decks, d, ...a).map((x) => x.id);

	it("by date, name and price, and whatever has no data at the end", () => {
		expect(ids("modificado", false)).toEqual(["rimuru", "coliseo", "milim", "shion"]);
		expect(ids("nombre", true)).toEqual(["coliseo", "rimuru", "milim", "shion"]);
		expect(ids("precio", false)).toEqual(["milim", "rimuru", "coliseo", "shion"]);
		expect(ids("precio", true)).toEqual(["rimuru", "milim", "coliseo", "shion"]);
	});

	it("with favorites on top", () => {
		expect(ids("modificado", false, true)[0]).toBe("milim");
	});

	it("by colors: the ones with fewer first", () => {
		expect(ids("colores", true)).toEqual(["shion", "milim", "rimuru", "coliseo"]);
	});
});

describe("group", () => {
	it("by tag, a deck in each of its own and then the untagged ones", () => {
		const g = groupDecks(decks, d, tags, "etiqueta");
		expect(g.map((x) => [x.id, x.decks.map((y) => y.id)])).toEqual([
			["t:es", ["milim", "shion"]],
			["t:tor", ["milim", "rimuru"]],
			["sin-etiqueta", ["coliseo"]],
		]);
	});

	it("by color, from fewer to more colors, and the ones without data at the end", () => {
		const g = groupDecks(decks, d, tags, "color");
		expect(g.map((x) => x.id)).toEqual(["c:13", "c:201", "c:213", "sin-datos"]);
	});

	it("by language: the one chosen by hand, even if the details are missing", () => {
		const used = decks.map((x) => (x.id === "coliseo" ? { ...x, langOverride: "es" } : x));
		const g = groupDecks(used, d, tags, "idioma");
		expect(g.map((x) => [x.id, x.decks.map((y) => y.id)])).toEqual([
			["l:en", ["rimuru"]],
			["l:es", ["milim", "shion", "coliseo"]],
		]);
	});

	it("by kind", () => {
		const g = groupDecks(decks, d, tags, "clase");
		expect(g.map((x) => x.id)).toEqual(["k:commander", "k:limited", "sin-datos"]);
	});
});

describe("helpers", () => {
	it("count", () => {
		const c = countDecks(decks);
		expect(c.porEtiqueta.get("es")).toBe(2);
		expect(c.sinEtiqueta).toBe(1);
		expect(c.favoritos).toBe(1);
	});

	it("normalize", () => {
		expect(normalize("Señora ÁNGEL")).toBe("senora angel");
	});

	it("selecting with Ctrl and with Shift", () => {
		const v = ["a", "b", "c", "d"];
		expect(updateSelection([], v, "b", null, "alternar")).toEqual(["b"]);
		expect(updateSelection(["b"], v, "b", "b", "alternar")).toEqual([]);
		expect(updateSelection(["b"], v, "d", "b", "tramo")).toEqual(["b", "c", "d"]);
		expect(updateSelection([], v, "a", "c", "tramo")).toEqual(["a", "b", "c"]);
	});
});

describe("the finger selection mode", () => {
	const without = { shiftKey: false, ctrlKey: false, metaKey: false };

	it("tapping a deck with nothing selected opens it", () => {
		expect(clickIntent(0, without)).toBe("abrir");
	});

	it("with something selected, taps add or remove instead of opening", () => {
		expect(clickIntent(1, without)).toBe("alternar");
		expect(clickIntent(5, without)).toBe("alternar");
	});

	it("Ctrl and Cmd add even if nothing is selected; Shift picks the range", () => {
		expect(clickIntent(0, { ...without, ctrlKey: true })).toBe("alternar");
		expect(clickIntent(0, { ...without, metaKey: true })).toBe("alternar");
		expect(clickIntent(3, { ...without, shiftKey: true })).toBe("tramo");
	});

	it("long-pressing selects the deck and enters selection mode", () => {
		expect(enterSelection([], "a")).toEqual(["a"]);
		expect(enterSelection(["a"], "b")).toEqual(["a", "b"]);
	});

	it("long-pressing an already selected one does not remove it", () => {
		expect(enterSelection(["a", "b"], "a")).toEqual(["a", "b"]);
	});

	it("tapping the only selected one removes it and leaves selection mode", () => {
		const v = ["a", "b", "c"];
		const before = enterSelection([], "b");
		expect(clickIntent(before.length, noKeys())).toBe("alternar");
		expect(updateSelection(before, v, "b", null, "alternar")).toEqual([]);
		expect(clickIntent(0, noKeys())).toBe("abrir");
	});
});

function noKeys() {
	return { shiftKey: false, ctrlKey: false, metaKey: false };
}
