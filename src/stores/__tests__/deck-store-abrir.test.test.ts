import { beforeEach, describe, expect, it, vi } from "vitest";
import type { Deck } from "@/bindings/Deck";
import type { DeckCard } from "@/bindings/DeckCard";

const calls: { cmd: string; args: Record<string, unknown> }[] = [];
let last: string | null = null;
const existing = new Map<string, Deck>();
vi.mock("@/lib/ipc", () => ({
	call: vi.fn(async (cmd: string, args: Record<string, unknown>) => {
		calls.push({ cmd, args });
		switch (cmd) {
			case "app_setting_get":
				return last;
			case "app_setting_set":
				last = args.value as string;
				return null;
			case "deck_open": {
				const d = existing.get(args.id as string);
				if (!d) throw { code: "NotFound", params: {} };
				return d;
			}
			case "deck_create":
				return makeDeck("nuevo", args.name as string);
			case "deck_save":
				return { updatedAt: 1 };
		}
		throw new Error(`unexpected command ${cmd}`);
	}),
}));

import { emptySlots } from "@/lib/deck-ops";
import {
	lendDeck,
	mergeCards,
	openDeck,
	openInitialDeck,
	saveNow,
	startAutosave,
	useDeck,
} from "@/stores/deck-store";

function makeDeck(id: string, name = "Deck"): Deck {
	return {
		id,
		name,
		decklistText: "",
		cards: [],
		settings: {} as Deck["settings"],
		defaultBack: null,
		schemaVersion: 1,
	};
}

const orders = () => calls.map((l) => l.cmd);

describe("opening and saving decks", () => {
	beforeEach(() => {
		calls.length = 0;
		last = null;
		existing.clear();
		useDeck.setState({ deck: null, guardado: "saved", version: 0, pasado: [], futuro: [] });
	});

	it("opens the last used deck", async () => {
		existing.set("d1", makeDeck("d1", "Elfos"));
		last = "d1";
		const d = await openInitialDeck("Nuevo deck");
		expect(d.name).toBe("Elfos");
		expect(useDeck.getState().deck?.id).toBe("d1");
		expect(orders()).not.toContain("deck_create");
	});

	it("without a last deck it creates one with the given name and remembers it", async () => {
		const d = await openInitialDeck("Nuevo deck");
		expect(d.name).toBe("Nuevo deck");
		expect(last).toBe("nuevo");
		expect(useDeck.getState().deck?.id).toBe("nuevo");
	});

	it("if the last deck no longer exists, it creates a new one", async () => {
		last = "borrado";
		const d = await openInitialDeck("Nuevo deck");
		expect(d.id).toBe("nuevo");
		expect(orders()).toEqual(["app_setting_get", "deck_open", "deck_create", "app_setting_set"]);
	});

	it("saveNow does nothing if it is saved or there is no deck", async () => {
		await saveNow();
		useDeck.getState().cargar(makeDeck("d1"));
		await saveNow();
		expect(orders()).toEqual([]);
	});

	it("saveNow saves what is pending and marks it saved", async () => {
		useDeck.getState().cargar(makeDeck("d1"));
		useDeck.getState().setCartas((c) => [...c, ...emptySlots(2)]);
		await saveNow();
		expect(orders()).toEqual(["deck_save"]);
		expect((calls[0].args.deck as Deck).cards).toHaveLength(2);
		expect(useDeck.getState().guardado).toBe("saved");
	});

	it("opening another deck saves the current one first, loads it without history and remembers it", async () => {
		existing.set("d2", makeDeck("d2", "Goblins"));
		useDeck.getState().cargar(makeDeck("d1"));
		useDeck.getState().setCartas((c) => [...c, ...emptySlots(1)]);
		const d = await openDeck("d2");
		expect(orders()).toEqual(["deck_save", "deck_open", "app_setting_set"]);
		expect(d.name).toBe("Goblins");
		expect(useDeck.getState().pasado).toHaveLength(0);
		expect(useDeck.getState().guardado).toBe("saved");
		expect(last).toBe("d2");
	});

	it("if opening fails, the current deck stays open", async () => {
		useDeck.getState().cargar(makeDeck("d1"));
		await expect(openDeck("no-existe")).rejects.toEqual({ code: "NotFound", params: {} });
		expect(useDeck.getState().deck?.id).toBe("d1");
	});
});

describe("refrescarCartas", () => {
	const card = (id: string, extra: Partial<DeckCard> = {}) =>
		({ ...emptySlots(1)[0], id, ...extra }) as DeckCard;

	beforeEach(() => {
		useDeck.getState().cargar({ ...makeDeck("d1"), cards: [card("a"), card("b"), card("c")] });
	});

	it("swaps the cards that are still the same, without entering the history", () => {
		const before = useDeck.getState().deck?.cards ?? [];
		const next = card("b", { locked: true });
		useDeck.getState().refrescarCartas(before, [next]);
		const s = useDeck.getState();
		expect(s.deck?.cards[1]).toBe(next);
		expect(s.deck?.cards[0]).toBe(before[0]);
		expect(s.pasado).toHaveLength(0);
		expect(s.guardado).toBe("dirty");
		expect(s.version).toBe(1);
	});

	it("if the user changed the card meanwhile, their change wins", () => {
		const before = useDeck.getState().deck?.cards ?? [];
		useDeck
			.getState()
			.setCartas((cs) => cs.map((c) => (c.id === "b" ? { ...c, locked: true } : c)));
		const userCard = useDeck.getState().deck?.cards[1];
		const version = useDeck.getState().version;
		useDeck.getState().refrescarCartas(before, [card("b", { meta: {} as DeckCard["meta"] })]);
		expect(useDeck.getState().deck?.cards[1]).toBe(userCard);
		// Nothing changed: neither version nor save.
		expect(useDeck.getState().version).toBe(version);
	});

	it("ignores cards no longer in the deck and empty lists", () => {
		const before = useDeck.getState().deck?.cards ?? [];
		useDeck.getState().refrescarCartas(before, [card("z")]);
		useDeck.getState().refrescarCartas(before, []);
		expect(useDeck.getState().version).toBe(0);
		expect(useDeck.getState().guardado).toBe("saved");
	});

	it("without a deck it does nothing", () => {
		useDeck.setState({ deck: null });
		expect(() => useDeck.getState().refrescarCartas([], [card("a")])).not.toThrow();
	});
});

describe("history", () => {
	it("undo and redo with nothing to do change nothing", () => {
		useDeck.getState().cargar(makeDeck("d1"));
		useDeck.getState().deshacer();
		useDeck.getState().rehacer();
		expect(useDeck.getState().version).toBe(0);
		expect(useDeck.getState().guardado).toBe("saved");
	});

	it("changes without a deck are ignored", () => {
		useDeck.setState({ deck: null, version: 0 });
		useDeck.getState().setCartas((c) => [...c, ...emptySlots(1)]);
		useDeck.getState().setSinHistorial({ name: "x" });
		expect(useDeck.getState().deck).toBeNull();
		expect(useDeck.getState().version).toBe(0);
	});

	it("the history does not grow without limit", () => {
		useDeck.getState().cargar(makeDeck("d1"));
		for (let i = 0; i < 500; i++) useDeck.getState().setCartas((c) => [...c, ...emptySlots(1)]);
		const n = useDeck.getState().pasado.length;
		expect(n).toBeGreaterThan(0);
		expect(n).toBeLessThan(500);
	});

	it("undo also restores the settings and the back", () => {
		useDeck.getState().cargar(makeDeck("d1"));
		const settings = useDeck.getState().deck?.settings;
		useDeck.getState().setAjustes((s) => ({ ...s, fillCorners: true }));
		useDeck.getState().aplicar(() => ({ defaultBack: { blob: "x" } as Deck["defaultBack"] }));
		useDeck.getState().deshacer();
		useDeck.getState().deshacer();
		expect(useDeck.getState().deck?.settings).toBe(settings);
		expect(useDeck.getState().deck?.defaultBack).toBeNull();
	});
});

describe("lending the open deck to Rust", () => {
	const card = (id: string, extra: Partial<DeckCard> = {}) =>
		({ ...emptySlots(1)[0], id, ...extra }) as DeckCard;

	beforeEach(() => {
		calls.length = 0;
		existing.clear();
		vi.useRealTimers();
	});

	it("if it is not the open deck, it does nothing", async () => {
		useDeck.getState().cargar(makeDeck("d1"));
		expect(await lendDeck("d2", { conservar: false })).toBeNull();
		expect(orders()).toEqual([]);
	});

	it("replace: saves what is pending, does not save during it and reloads Rust's without history", async () => {
		useDeck.getState().cargar(makeDeck("d1"));
		useDeck.getState().setCartas((c) => [...c, card("vieja")]);
		const giveBack = await lendDeck("d1", { conservar: false });
		expect(orders()).toEqual(["deck_save"]);
		// While Rust replaces it, neither saveNow nor the autosave overwrite it.
		useDeck.getState().setCartas((c) => [...c, card("otra")]);
		await saveNow();
		expect(orders()).toEqual(["deck_save"]);
		existing.set("d1", { ...makeDeck("d1"), cards: [card("nueva")] });
		await giveBack?.();
		const s = useDeck.getState();
		expect(s.deck?.cards.map((c) => c.id)).toEqual(["nueva"]);
		expect(s.pasado).toHaveLength(0);
		expect(s.guardado).toBe("saved");
		// Returning twice does nothing more.
		await giveBack?.();
		expect(orders()).toEqual(["deck_save", "deck_open"]);
	});

	it("the autosave waits while it is lent", async () => {
		vi.useFakeTimers();
		const stop = startAutosave(10);
		useDeck.getState().cargar(makeDeck("d1"));
		const giveBack = await lendDeck("d1", { conservar: false });
		useDeck.getState().setCartas((c) => [...c, card("x")]);
		await vi.advanceTimersByTimeAsync(50);
		expect(orders()).not.toContain("deck_save");
		existing.set("d1", makeDeck("d1"));
		await giveBack?.();
		await vi.advanceTimersByTimeAsync(50);
		expect(orders()).toEqual(["deck_open"]);
		stop();
		vi.useRealTimers();
	});

	it("complete: keeps what the person changed and takes Rust's for the rest", async () => {
		useDeck.getState().cargar({ ...makeDeck("d1"), cards: [card("a"), card("b")] });
		const giveBack = await lendDeck("d1", { conservar: true });
		useDeck
			.getState()
			.setCartas((cs) => cs.map((c) => (c.id === "b" ? { ...c, locked: true } : c)));
		existing.set("d1", {
			...makeDeck("d1"),
			cards: [card("a", { meta: { lang: "fr" } as DeckCard["meta"] }), card("b")],
		});
		// Saving meanwhile merges with what is already in Rust.
		await saveNow();
		const saved = calls.find((l) => l.cmd === "deck_save")?.args.deck as Deck;
		expect(saved.cards[0].meta).toEqual({ lang: "fr" });
		expect(saved.cards[1].locked).toBe(true);
		await giveBack?.();
		const cs = useDeck.getState().deck?.cards ?? [];
		expect(cs[0].meta).toEqual({ lang: "fr" });
		expect(cs[1].locked).toBe(true);
	});

	it("mergeCards", () => {
		const a = card("a");
		const b = card("b");
		const b2 = { ...b, locked: true };
		const fromRust = [card("a", { locked: true }), card("b")];
		const r = mergeCards([a, b], [a, b2, card("c")], fromRust);
		expect(r[0]).toBe(fromRust[0]);
		expect(r[1]).toBe(b2);
		expect(r[2].id).toBe("c");
	});
});
