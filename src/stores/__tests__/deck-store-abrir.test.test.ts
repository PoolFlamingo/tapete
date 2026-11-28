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
		throw new Error(`orden inesperada ${cmd}`);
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

describe("abrir y guardar decks", () => {
	beforeEach(() => {
		calls.length = 0;
		last = null;
		existing.clear();
		useDeck.setState({ deck: null, guardado: "saved", version: 0, pasado: [], futuro: [] });
	});

	it("abre el último deck usado", async () => {
		existing.set("d1", makeDeck("d1", "Elfos"));
		last = "d1";
		const d = await openInitialDeck("Nuevo deck");
		expect(d.name).toBe("Elfos");
		expect(useDeck.getState().deck?.id).toBe("d1");
		expect(orders()).not.toContain("deck_create");
	});

	it("sin último deck crea uno con el nombre dado y lo recuerda", async () => {
		const d = await openInitialDeck("Nuevo deck");
		expect(d.name).toBe("Nuevo deck");
		expect(last).toBe("nuevo");
		expect(useDeck.getState().deck?.id).toBe("nuevo");
	});

	it("si el último deck ya no existe, crea uno nuevo", async () => {
		last = "borrado";
		const d = await openInitialDeck("Nuevo deck");
		expect(d.id).toBe("nuevo");
		expect(orders()).toEqual(["app_setting_get", "deck_open", "deck_create", "app_setting_set"]);
	});

	it("guardarAhora no hace nada si está guardado o no hay deck", async () => {
		await saveNow();
		useDeck.getState().cargar(makeDeck("d1"));
		await saveNow();
		expect(orders()).toEqual([]);
	});

	it("guardarAhora guarda lo pendiente y lo marca guardado", async () => {
		useDeck.getState().cargar(makeDeck("d1"));
		useDeck.getState().setCartas((c) => [...c, ...emptySlots(2)]);
		await saveNow();
		expect(orders()).toEqual(["deck_save"]);
		expect((calls[0].args.deck as Deck).cards).toHaveLength(2);
		expect(useDeck.getState().guardado).toBe("saved");
	});

	it("abrir otro deck guarda antes el actual, lo carga sin historial y lo recuerda", async () => {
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

	it("si abrir falla, el deck actual sigue abierto", async () => {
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

	it("cambia las cartas que siguen igual, sin entrar en el historial", () => {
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

	it("si el usuario cambió la carta entretanto, gana su cambio", () => {
		const before = useDeck.getState().deck?.cards ?? [];
		useDeck
			.getState()
			.setCartas((cs) => cs.map((c) => (c.id === "b" ? { ...c, locked: true } : c)));
		const userCard = useDeck.getState().deck?.cards[1];
		const version = useDeck.getState().version;
		useDeck.getState().refrescarCartas(before, [card("b", { meta: {} as DeckCard["meta"] })]);
		expect(useDeck.getState().deck?.cards[1]).toBe(userCard);
		// Nada cambió: ni versión ni guardado.
		expect(useDeck.getState().version).toBe(version);
	});

	it("ignora las cartas que ya no están en el deck y las listas vacías", () => {
		const before = useDeck.getState().deck?.cards ?? [];
		useDeck.getState().refrescarCartas(before, [card("z")]);
		useDeck.getState().refrescarCartas(before, []);
		expect(useDeck.getState().version).toBe(0);
		expect(useDeck.getState().guardado).toBe("saved");
	});

	it("sin deck no hace nada", () => {
		useDeck.setState({ deck: null });
		expect(() => useDeck.getState().refrescarCartas([], [card("a")])).not.toThrow();
	});
});

describe("historial", () => {
	it("deshacer y rehacer sin nada que hacer no cambian nada", () => {
		useDeck.getState().cargar(makeDeck("d1"));
		useDeck.getState().deshacer();
		useDeck.getState().rehacer();
		expect(useDeck.getState().version).toBe(0);
		expect(useDeck.getState().guardado).toBe("saved");
	});

	it("los cambios sin deck se ignoran", () => {
		useDeck.setState({ deck: null, version: 0 });
		useDeck.getState().setCartas((c) => [...c, ...emptySlots(1)]);
		useDeck.getState().setSinHistorial({ name: "x" });
		expect(useDeck.getState().deck).toBeNull();
		expect(useDeck.getState().version).toBe(0);
	});

	it("el historial no crece sin límite", () => {
		useDeck.getState().cargar(makeDeck("d1"));
		for (let i = 0; i < 500; i++) useDeck.getState().setCartas((c) => [...c, ...emptySlots(1)]);
		const n = useDeck.getState().pasado.length;
		expect(n).toBeGreaterThan(0);
		expect(n).toBeLessThan(500);
	});

	it("deshacer también devuelve los ajustes y el dorso", () => {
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

describe("prestar el deck abierto a Rust", () => {
	const card = (id: string, extra: Partial<DeckCard> = {}) =>
		({ ...emptySlots(1)[0], id, ...extra }) as DeckCard;

	beforeEach(() => {
		calls.length = 0;
		existing.clear();
		vi.useRealTimers();
	});

	it("si no es el deck abierto, no hace nada", async () => {
		useDeck.getState().cargar(makeDeck("d1"));
		expect(await lendDeck("d2", { conservar: false })).toBeNull();
		expect(orders()).toEqual([]);
	});

	it("reemplazar: guarda lo pendiente, no guarda durante y recarga lo de Rust sin historial", async () => {
		useDeck.getState().cargar(makeDeck("d1"));
		useDeck.getState().setCartas((c) => [...c, card("vieja")]);
		const giveBack = await lendDeck("d1", { conservar: false });
		expect(orders()).toEqual(["deck_save"]);
		// Mientras Rust lo reemplaza, ni guardarAhora ni el autoguardado lo pisan.
		useDeck.getState().setCartas((c) => [...c, card("otra")]);
		await saveNow();
		expect(orders()).toEqual(["deck_save"]);
		existing.set("d1", { ...makeDeck("d1"), cards: [card("nueva")] });
		await giveBack?.();
		const s = useDeck.getState();
		expect(s.deck?.cards.map((c) => c.id)).toEqual(["nueva"]);
		expect(s.pasado).toHaveLength(0);
		expect(s.guardado).toBe("saved");
		// Devolver dos veces no hace nada más.
		await giveBack?.();
		expect(orders()).toEqual(["deck_save", "deck_open"]);
	});

	it("el autoguardado espera mientras está prestado", async () => {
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

	it("completar: conserva lo que la persona cambió y toma lo de Rust para lo demás", async () => {
		useDeck.getState().cargar({ ...makeDeck("d1"), cards: [card("a"), card("b")] });
		const giveBack = await lendDeck("d1", { conservar: true });
		useDeck
			.getState()
			.setCartas((cs) => cs.map((c) => (c.id === "b" ? { ...c, locked: true } : c)));
		existing.set("d1", {
			...makeDeck("d1"),
			cards: [card("a", { meta: { lang: "fr" } as DeckCard["meta"] }), card("b")],
		});
		// Guardar entretanto mezcla con lo que ya está en Rust.
		await saveNow();
		const saved = calls.find((l) => l.cmd === "deck_save")?.args.deck as Deck;
		expect(saved.cards[0].meta).toEqual({ lang: "fr" });
		expect(saved.cards[1].locked).toBe(true);
		await giveBack?.();
		const cs = useDeck.getState().deck?.cards ?? [];
		expect(cs[0].meta).toEqual({ lang: "fr" });
		expect(cs[1].locked).toBe(true);
	});

	it("mezclarCartas", () => {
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
