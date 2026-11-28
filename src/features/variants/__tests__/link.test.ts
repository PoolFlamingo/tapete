import { beforeEach, describe, expect, it, vi } from "vitest";
import type { CardMeta } from "@/bindings/CardMeta";
import type { Deck } from "@/bindings/Deck";
import type { DeckCard } from "@/bindings/DeckCard";
import type { FaceImage } from "@/bindings/FaceImage";

vi.mock("@/lib/ipc", () => ({ call: vi.fn() }));

import { emptySlots } from "@/lib/deck-ops";
import { call } from "@/lib/ipc";
import { useDeck } from "@/stores/deck-store";
import { customCardsByImage, isLinked, link, unlink } from "../link";

const img = (c: string): FaceImage => ({
	blob: c.repeat(64),
	width: 1,
	height: 1,
	origin: "upload",
});

/** Una propia con la imagen `c` (o sin imagen con `null`). */
function customCard(id: string, c: string | null, extra: Partial<DeckCard> = {}): DeckCard {
	const [b] = emptySlots(1);
	return {
		...b,
		id,
		source: { kind: "custom" },
		front: c ? img(c) : null,
		meta: {
			...b.meta,
			name: `mía ${id}`,
			highres: true,
			imageStatus: "upload",
			langFallback: true,
		},
		...extra,
	};
}

function load(cards: DeckCard[]) {
	const deck: Deck = {
		id: "d",
		name: "t",
		decklistText: "",
		cards,
		settings: {} as Deck["settings"],
		defaultBack: null,
		schemaVersion: 1,
	};
	useDeck.getState().cargar(deck);
}
const cards = () => useDeck.getState().deck?.cards ?? [];
const byId = (id: string) => cards().find((c) => c.id === id);

const META: CardMeta = {
	name: "Sol Ring",
	set: "cmm",
	collectorNumber: "1",
	lang: "en",
	langFallback: true,
	layout: "normal",
	isDfc: false,
	imageStatus: "highres_scan",
	highres: false,
	typeLine: "Artifact",
};

describe("vincular", () => {
	beforeEach(() => {
		vi.mocked(call).mockResolvedValue(META as never);
		load([
			customCard("a", "a"),
			customCard("b", "a"),
			customCard("c", "c"),
			// Una de Scryfall con la misma imagen (no debería pasar, pero no se toca).
			{ ...customCard("s", "a"), source: { kind: "scryfall", scryfallId: "otra" } },
		]);
	});

	it("vincula la carta y sus copias con la misma imagen, y devuelve el nombre", async () => {
		await expect(link("a", "sf-1")).resolves.toBe("Sol Ring");
		expect(call).toHaveBeenCalledWith("card_link", { scryfallId: "sf-1" });
		expect(byId("a")?.source).toEqual({ kind: "custom", scryfallId: "sf-1" });
		expect(byId("b")?.source).toEqual({ kind: "custom", scryfallId: "sf-1" });
		expect(byId("c")?.source).toEqual({ kind: "custom" });
		expect(byId("s")?.source).toEqual({ kind: "scryfall", scryfallId: "otra" });
	});

	it("toma la info de Scryfall pero no el estado de su imagen", async () => {
		await link("a", "sf-1");
		const m = byId("a")?.meta;
		expect(m?.name).toBe("Sol Ring");
		expect(m?.typeLine).toBe("Artifact");
		expect(m?.imageStatus).toBeNull();
		expect(m?.highres).toBe(true);
		expect(m?.langFallback).toBe(false);
	});

	it("la imagen y los retoques de la carta no cambian", async () => {
		const before = byId("a");
		await link("a", "sf-1");
		expect(byId("a")?.front).toBe(before?.front);
		expect(byId("a")?.edits).toBe(before?.edits);
	});

	it("una propia sin imagen solo se vincula a sí misma", async () => {
		load([customCard("x", null), customCard("y", null)]);
		await link("x", "sf-2");
		expect(byId("x")?.source).toEqual({ kind: "custom", scryfallId: "sf-2" });
		expect(byId("y")?.source).toEqual({ kind: "custom" });
	});

	it("se deshace de una vez", async () => {
		await link("a", "sf-1");
		useDeck.getState().deshacer();
		expect(cards().every((c) => c.source.kind !== "custom" || !c.source.scryfallId)).toBe(true);
	});

	it("si Rust falla, el deck no cambia", async () => {
		vi.mocked(call).mockRejectedValueOnce({ code: "Network", params: {} });
		await expect(link("a", "sf-1")).rejects.toEqual({ code: "Network", params: {} });
		expect(useDeck.getState().pasado).toHaveLength(0);
	});

	it("revincular cambia el vínculo anterior", async () => {
		await link("a", "sf-1");
		await link("b", "sf-9");
		expect(byId("a")?.source).toEqual({ kind: "custom", scryfallId: "sf-9" });
	});
});

describe("vincular una carta con diseño", () => {
	const design = (id: string, sf: string) =>
		customCard(id, "a", {
			source: { kind: "custom", scryfallId: sf },
			front: img("z"),
			design: {
				before: {
					source: { kind: "custom", scryfallId: sf },
					front: img("a"),
					back: { kind: "deckDefault" },
					edits: {},
				},
			} as never,
		});

	beforeEach(() => vi.mocked(call).mockResolvedValue(META as never));

	it("a otra carta: pierde el diseño de la anterior y se queda con el vínculo nuevo", async () => {
		load([design("a", "viejo")]);
		await link("a", "nuevo");
		expect(byId("a")?.design).toBeUndefined();
		expect(byId("a")?.source).toEqual({ kind: "custom", scryfallId: "nuevo" });
		expect(byId("a")?.front).toEqual(img("a"));
	});

	it("a la misma carta: el diseño se conserva", async () => {
		load([design("a", "mismo")]);
		await link("a", "mismo");
		expect(byId("a")?.design).toBeDefined();
		expect(byId("a")?.front).toEqual(img("z"));
	});
});

describe("desvincular", () => {
	it("quita el vínculo a la carta y a sus copias con la misma imagen", () => {
		load([
			customCard("a", "a", { source: { kind: "custom", scryfallId: "s" } }),
			customCard("b", "a", { source: { kind: "custom", scryfallId: "s" } }),
			customCard("c", "c", { source: { kind: "custom", scryfallId: "s" } }),
		]);
		unlink("b");
		expect(byId("a")?.source).toEqual({ kind: "custom" });
		expect(byId("b")?.source).toEqual({ kind: "custom" });
		expect(byId("c")?.source).toEqual({ kind: "custom", scryfallId: "s" });
	});

	it("una carta que no existe no cambia nada", () => {
		load([customCard("a", "a", { source: { kind: "custom", scryfallId: "s" } })]);
		unlink("nada");
		expect(byId("a")?.source).toEqual({ kind: "custom", scryfallId: "s" });
	});
});

describe("propiasPorImagen", () => {
	beforeEach(() =>
		load([
			customCard("a", "a"),
			customCard("b", "a"),
			customCard("c", "c"),
			customCard("sin", null),
			{ ...customCard("s", "s"), source: { kind: "scryfall", scryfallId: "x" } },
		]),
	);

	it("una por imagen (la primera copia), sin las de Scryfall ni las que no tienen imagen", () => {
		expect(customCardsByImage().map((c) => c.id)).toEqual(["a", "c"]);
	});

	it("con ids, solo de entre esas", () => {
		expect(customCardsByImage(["b", "s", "sin"]).map((c) => c.id)).toEqual(["b"]);
		expect(customCardsByImage([]).map((c) => c.id)).toEqual([]);
	});

	it("sin deck, ninguna", () => {
		useDeck.setState({ deck: null });
		expect(customCardsByImage()).toEqual([]);
	});
});

describe("estaVinculada", () => {
	it("solo las propias con id de Scryfall", () => {
		expect(isLinked(customCard("a", "a"))).toBe(false);
		expect(isLinked(customCard("a", "a", { source: { kind: "custom", scryfallId: "s" } }))).toBe(
			true,
		);
		expect(isLinked(customCard("a", "a", { source: { kind: "custom", scryfallId: "" } }))).toBe(
			false,
		);
		expect(isLinked(customCard("a", "a", { source: { kind: "scryfall", scryfallId: "s" } }))).toBe(
			false,
		);
	});
});
