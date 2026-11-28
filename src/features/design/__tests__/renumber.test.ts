import { beforeEach, describe, expect, it, vi } from "vitest";
import type { CardDesign } from "@/bindings/CardDesign";
import type { Deck } from "@/bindings/Deck";
import type { DeckCard } from "@/bindings/DeckCard";

vi.mock("@/lib/ipc", () => ({ call: vi.fn() }));
vi.mock("sonner", () => ({ toast: { error: vi.fn(), success: vi.fn() } }));

import { toast } from "sonner";
import { emptySlots } from "@/lib/deck-ops";
import { call } from "@/lib/ipc";
import { useDeck } from "@/stores/deck-store";
import { useUi } from "@/stores/ui-store";
import { applyChanged, rebuildThumbnails, renumber } from "../renumber";

const t = (es: string, p?: Record<string, string | number>) =>
	es.replace(/\{(\w+)\}/g, (_, k) => String(p?.[k]));
const message = (e: unknown) => `error: ${(e as { code: string }).code}`;

/** Lo que responde Rust en cada prueba (por comando). */
function respond(f: (cmd: string, args: { cards: DeckCard[]; lang: string }) => unknown) {
	vi.mocked(call).mockImplementation(f as never);
}

function makeCard(id: string, cardNumber?: string): DeckCard {
	const [b] = emptySlots(1);
	return {
		...b,
		id,
		source: { kind: "scryfall", scryfallId: `s-${id}` },
		...(cardNumber !== undefined
			? { design: { status: "draft", footer: { number: cardNumber } } as unknown as CardDesign }
			: {}),
	};
}

function load(cards: DeckCard[]) {
	const deck = {
		id: "d",
		name: "t",
		decklistText: "",
		cards,
		settings: { designLang: "es" } as Deck["settings"],
		defaultBack: null,
		schemaVersion: 1,
	};
	useDeck.getState().cargar(deck);
	useUi.getState().anunciar(null);
}
const cards = () => useDeck.getState().deck?.cards ?? [];
const cardNumber = (c: DeckCard) => c.design?.footer.number;

describe("aplicarCambiadas", () => {
	beforeEach(() => load([makeCard("a", "0001"), makeCard("b"), makeCard("c", "0003")]));

	it("cambia solo las cartas que llegan, por id, en un paso de historial", () => {
		applyChanged([makeCard("c", "0002"), makeCard("zz", "9999")]);
		expect(cards().map((c) => c.id)).toEqual(["a", "b", "c"]);
		expect(cardNumber(cards()[2])).toBe("0002");
		expect(useDeck.getState().pasado).toHaveLength(1);
		useDeck.getState().deshacer();
		expect(cardNumber(cards()[2])).toBe("0003");
	});

	it("una lista vacía no apunta nada en el historial", () => {
		applyChanged([]);
		expect(useDeck.getState().pasado).toHaveLength(0);
		expect(useDeck.getState().guardado).toBe("saved");
	});
});

describe("renumerar", () => {
	beforeEach(() => load([makeCard("a", "0005"), makeCard("b", "0001")]));

	it("manda las cartas del deck y el idioma del diseño, y aplica lo que vuelve", async () => {
		respond((cmd, args) => {
			expect(cmd).toBe("design_renumber");
			expect(args.lang).toBe("es");
			expect(args.cards.map((c) => c.id)).toEqual(["a", "b"]);
			return [makeCard("a", "0001"), makeCard("b", "0002")];
		});
		await renumber(t, message);
		expect(cards().map(cardNumber)).toEqual(["0001", "0002"]);
		expect(useUi.getState().ultimaAccion).toBe("2 cards renumbered");
	});

	it("si no cambia nada, lo dice y no toca el historial", async () => {
		respond(() => []);
		await renumber(t, message);
		expect(useUi.getState().ultimaAccion).toBe("Numbering was already up to date");
		expect(useDeck.getState().pasado).toHaveLength(0);
	});

	it("un error de Rust sale en un aviso y el deck se queda igual", async () => {
		respond(() => Promise.reject({ code: "Io", params: {} }));
		await renumber(t, message);
		expect(toast.error).toHaveBeenCalledWith("error: Io");
		expect(cards().map(cardNumber)).toEqual(["0005", "0001"]);
		expect(useUi.getState().ultimaAccion).toBeNull();
	});

	it("sin deck abierto no llama a Rust", async () => {
		useDeck.setState({ deck: null });
		await renumber(t, message);
		expect(call).not.toHaveBeenCalled();
	});
});

describe("rehacerMiniaturas", () => {
	it("sin cartas diseñadas no llama a Rust", async () => {
		load([makeCard("a"), makeCard("b")]);
		await rebuildThumbnails();
		expect(call).not.toHaveBeenCalled();
	});

	it("sin deck no hace nada", async () => {
		useDeck.setState({ deck: null });
		await rebuildThumbnails();
		expect(call).not.toHaveBeenCalled();
	});

	it("pone las miniaturas nuevas sin apuntarlo en el historial", async () => {
		load([makeCard("a", "0001"), makeCard("b")]);
		respond((cmd, args) => {
			expect(cmd).toBe("design_rerender");
			expect(args.lang).toBe("es");
			return [{ ...args.cards[0], meta: { ...args.cards[0].meta, name: "nueva" } }];
		});
		await rebuildThumbnails();
		expect(cards()[0].meta.name).toBe("nueva");
		expect(useDeck.getState().pasado).toHaveLength(0);
		expect(useDeck.getState().guardado).toBe("dirty");
	});

	it("si el usuario cambió la carta mientras tanto, gana su cambio", async () => {
		load([makeCard("a", "0001")]);
		respond(async (_cmd, args) => {
			// Mientras Rust pinta, el usuario edita la carta.
			useDeck.getState().setCartas((cs) => cs.map((c) => ({ ...c, locked: true })));
			return [{ ...args.cards[0], meta: { ...args.cards[0].meta, name: "nueva" } }];
		});
		await rebuildThumbnails();
		expect(cards()[0].locked).toBe(true);
		expect(cards()[0].meta.name).toBe("");
	});

	it("un error se calla (se rehará la próxima vez)", async () => {
		load([makeCard("a", "0001")]);
		respond(() => Promise.reject({ code: "Io", params: {} }));
		await expect(rebuildThumbnails()).resolves.toBeUndefined();
		expect(toast.error).not.toHaveBeenCalled();
	});
});
