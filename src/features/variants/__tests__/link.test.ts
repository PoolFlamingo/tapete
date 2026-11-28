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

/** A custom card with the image `c` (or without an image with `null`). */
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

describe("link", () => {
	beforeEach(() => {
		vi.mocked(call).mockResolvedValue(META as never);
		load([
			customCard("a", "a"),
			customCard("b", "a"),
			customCard("c", "c"),
			// A Scryfall one with the same image (should not happen, but it is not touched).
			{ ...customCard("s", "a"), source: { kind: "scryfall", scryfallId: "otra" } },
		]);
	});

	it("links the card and its copies with the same image, and returns the name", async () => {
		await expect(link("a", "sf-1")).resolves.toBe("Sol Ring");
		expect(call).toHaveBeenCalledWith("card_link", { scryfallId: "sf-1" });
		expect(byId("a")?.source).toEqual({ kind: "custom", scryfallId: "sf-1" });
		expect(byId("b")?.source).toEqual({ kind: "custom", scryfallId: "sf-1" });
		expect(byId("c")?.source).toEqual({ kind: "custom" });
		expect(byId("s")?.source).toEqual({ kind: "scryfall", scryfallId: "otra" });
	});

	it("takes the Scryfall info but not the state of its image", async () => {
		await link("a", "sf-1");
		const m = byId("a")?.meta;
		expect(m?.name).toBe("Sol Ring");
		expect(m?.typeLine).toBe("Artifact");
		expect(m?.imageStatus).toBeNull();
		expect(m?.highres).toBe(true);
		expect(m?.langFallback).toBe(false);
	});

	it("the card's image and adjustments do not change", async () => {
		const before = byId("a");
		await link("a", "sf-1");
		expect(byId("a")?.front).toBe(before?.front);
		expect(byId("a")?.edits).toBe(before?.edits);
	});

	it("a custom card without an image only links itself", async () => {
		load([customCard("x", null), customCard("y", null)]);
		await link("x", "sf-2");
		expect(byId("x")?.source).toEqual({ kind: "custom", scryfallId: "sf-2" });
		expect(byId("y")?.source).toEqual({ kind: "custom" });
	});

	it("it is undone in one go", async () => {
		await link("a", "sf-1");
		useDeck.getState().deshacer();
		expect(cards().every((c) => c.source.kind !== "custom" || !c.source.scryfallId)).toBe(true);
	});

	it("if Rust fails, the deck does not change", async () => {
		vi.mocked(call).mockRejectedValueOnce({ code: "Network", params: {} });
		await expect(link("a", "sf-1")).rejects.toEqual({ code: "Network", params: {} });
		expect(useDeck.getState().pasado).toHaveLength(0);
	});

	it("relinking changes the previous link", async () => {
		await link("a", "sf-1");
		await link("b", "sf-9");
		expect(byId("a")?.source).toEqual({ kind: "custom", scryfallId: "sf-9" });
	});
});

describe("linking a designed card", () => {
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

	it("to another card: it loses the previous one's design and keeps the new link", async () => {
		load([design("a", "viejo")]);
		await link("a", "nuevo");
		expect(byId("a")?.design).toBeUndefined();
		expect(byId("a")?.source).toEqual({ kind: "custom", scryfallId: "nuevo" });
		expect(byId("a")?.front).toEqual(img("a"));
	});

	it("to the same card: the design is kept", async () => {
		load([design("a", "mismo")]);
		await link("a", "mismo");
		expect(byId("a")?.design).toBeDefined();
		expect(byId("a")?.front).toEqual(img("z"));
	});
});

describe("unlink", () => {
	it("removes the link from the card and its copies with the same image", () => {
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

	it("a card that does not exist changes nothing", () => {
		load([customCard("a", "a", { source: { kind: "custom", scryfallId: "s" } })]);
		unlink("nada");
		expect(byId("a")?.source).toEqual({ kind: "custom", scryfallId: "s" });
	});
});

describe("customCardsByImage", () => {
	beforeEach(() =>
		load([
			customCard("a", "a"),
			customCard("b", "a"),
			customCard("c", "c"),
			customCard("sin", null),
			{ ...customCard("s", "s"), source: { kind: "scryfall", scryfallId: "x" } },
		]),
	);

	it("one per image (the first copy), without the Scryfall ones or those without an image", () => {
		expect(customCardsByImage().map((c) => c.id)).toEqual(["a", "c"]);
	});

	it("with ids, only from among those", () => {
		expect(customCardsByImage(["b", "s", "sin"]).map((c) => c.id)).toEqual(["b"]);
		expect(customCardsByImage([]).map((c) => c.id)).toEqual([]);
	});

	it("without a deck, none", () => {
		useDeck.setState({ deck: null });
		expect(customCardsByImage()).toEqual([]);
	});
});

describe("isLinked", () => {
	it("only custom cards with a Scryfall id", () => {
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
