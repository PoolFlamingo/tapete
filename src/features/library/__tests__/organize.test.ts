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
	// «coliseo» aún sin detalles.
};

describe("filtrar", () => {
	const ids = (f: Partial<typeof EMPTY_FILTERS>) =>
		filterDecks(decks, d, tags, { ...EMPTY_FILTERS, ...f }).map((x) => x.id);

	it("sin filtros, todos", () => {
		expect(ids({})).toEqual(["milim", "rimuru", "shion", "coliseo"]);
		expect(hasFilters(EMPTY_FILTERS)).toBe(false);
	});

	it("el texto busca en nombre, portada, notas, etiquetas y cartas, sin tildes", () => {
		expect(ids({ texto: "milim" })).toEqual(["milim"]);
		expect(ids({ texto: "tirana" })).toEqual(["shion"]);
		expect(ids({ texto: "viernes" })).toEqual(["milim"]);
		expect(ids({ texto: "espanol" })).toEqual(["milim", "shion"]);
		expect(ids({ texto: "sol ring" })).toEqual(["milim"]);
		expect(ids({ texto: "es torneo" })).toEqual(["milim"]);
	});

	it("etiquetas: alguna o todas, sin etiqueta y favoritos", () => {
		expect(ids({ etiquetas: ["es", "tor"] })).toEqual(["milim", "rimuru", "shion"]);
		expect(ids({ etiquetas: ["es", "tor"], todasLasEtiquetas: true })).toEqual(["milim"]);
		expect(ids({ sinEtiqueta: true })).toEqual(["coliseo"]);
		expect(ids({ favoritos: true })).toEqual(["milim"]);
	});

	it("colores: los incluye, exactos o dentro de ellos; sin detalles no pasa", () => {
		expect(ids({ colores: ["U"] })).toEqual(["milim", "rimuru"]);
		expect(ids({ colores: ["U", "R"], modoColor: "exacto" })).toEqual(["rimuru"]);
		expect(ids({ colores: ["U", "R"], modoColor: "dentro" })).toEqual(["rimuru", "shion"]);
		expect(ids({ colores: ["C"] })).toEqual([]);
	});

	it("clase, formato, idioma, diseños y propias", () => {
		expect(ids({ clases: ["limited"] })).toEqual(["shion"]);
		expect(ids({ formato: "commander" })).toEqual(["milim"]);
		expect(ids({ idioma: "es" })).toEqual(["milim", "shion"]);
		expect(ids({ conDisenos: true })).toEqual(["rimuru"]);
		expect(ids({ conPropias: true })).toEqual(["shion"]);
	});

	it("el idioma elegido a mano manda sobre el calculado", () => {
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

describe("ordenar", () => {
	const ids = (
		...a: Parameters<typeof sortDecks> extends [unknown, unknown, ...infer R] ? R : never
	) => sortDecks(decks, d, ...a).map((x) => x.id);

	it("por fecha, nombre y precio, y lo que no tiene dato al final", () => {
		expect(ids("modificado", false)).toEqual(["rimuru", "coliseo", "milim", "shion"]);
		expect(ids("nombre", true)).toEqual(["coliseo", "rimuru", "milim", "shion"]);
		expect(ids("precio", false)).toEqual(["milim", "rimuru", "coliseo", "shion"]);
		expect(ids("precio", true)).toEqual(["rimuru", "milim", "coliseo", "shion"]);
	});

	it("con favoritos arriba", () => {
		expect(ids("modificado", false, true)[0]).toBe("milim");
	});

	it("por colores: primero los de menos", () => {
		expect(ids("colores", true)).toEqual(["shion", "milim", "rimuru", "coliseo"]);
	});
});

describe("agrupar", () => {
	it("por etiqueta, un deck en cada una de las suyas y luego los sin etiqueta", () => {
		const g = groupDecks(decks, d, tags, "etiqueta");
		expect(g.map((x) => [x.id, x.decks.map((y) => y.id)])).toEqual([
			["t:es", ["milim", "shion"]],
			["t:tor", ["milim", "rimuru"]],
			["sin-etiqueta", ["coliseo"]],
		]);
	});

	it("por color, de menos a más colores, y los que no tienen datos al final", () => {
		const g = groupDecks(decks, d, tags, "color");
		expect(g.map((x) => x.id)).toEqual(["c:13", "c:201", "c:213", "sin-datos"]);
	});

	it("por idioma: el elegido a mano, aunque falten los detalles", () => {
		const used = decks.map((x) => (x.id === "coliseo" ? { ...x, langOverride: "es" } : x));
		const g = groupDecks(used, d, tags, "idioma");
		expect(g.map((x) => [x.id, x.decks.map((y) => y.id)])).toEqual([
			["l:en", ["rimuru"]],
			["l:es", ["milim", "shion", "coliseo"]],
		]);
	});

	it("por clase", () => {
		const g = groupDecks(decks, d, tags, "clase");
		expect(g.map((x) => x.id)).toEqual(["k:commander", "k:limited", "sin-datos"]);
	});
});

describe("ayudas", () => {
	it("contar", () => {
		const c = countDecks(decks);
		expect(c.porEtiqueta.get("es")).toBe(2);
		expect(c.sinEtiqueta).toBe(1);
		expect(c.favoritos).toBe(1);
	});

	it("normalizar", () => {
		expect(normalize("Señora ÁNGEL")).toBe("senora angel");
	});

	it("seleccionar con Ctrl y con Mayús", () => {
		const v = ["a", "b", "c", "d"];
		expect(updateSelection([], v, "b", null, "alternar")).toEqual(["b"]);
		expect(updateSelection(["b"], v, "b", "b", "alternar")).toEqual([]);
		expect(updateSelection(["b"], v, "d", "b", "tramo")).toEqual(["b", "c", "d"]);
		expect(updateSelection([], v, "a", "c", "tramo")).toEqual(["a", "b", "c"]);
	});
});

describe("el modo selección del dedo", () => {
	const without = { shiftKey: false, ctrlKey: false, metaKey: false };

	it("tocar un deck sin nada elegido lo abre", () => {
		expect(clickIntent(0, without)).toBe("abrir");
	});

	it("con algo elegido, los toques suman o quitan en vez de abrir", () => {
		expect(clickIntent(1, without)).toBe("alternar");
		expect(clickIntent(5, without)).toBe("alternar");
	});

	it("Ctrl y Cmd suman aunque no haya nada elegido; Mayús elige el tramo", () => {
		expect(clickIntent(0, { ...without, ctrlKey: true })).toBe("alternar");
		expect(clickIntent(0, { ...without, metaKey: true })).toBe("alternar");
		expect(clickIntent(3, { ...without, shiftKey: true })).toBe("tramo");
	});

	it("mantener pulsado elige el deck y entra en el modo selección", () => {
		expect(enterSelection([], "a")).toEqual(["a"]);
		expect(enterSelection(["a"], "b")).toEqual(["a", "b"]);
	});

	it("mantener pulsado uno ya elegido no lo quita", () => {
		expect(enterSelection(["a", "b"], "a")).toEqual(["a", "b"]);
	});

	it("tocar el único elegido lo quita y se sale del modo selección", () => {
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
