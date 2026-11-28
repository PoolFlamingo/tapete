import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import type { Deck } from "@/bindings/Deck";

const calls: { cmd: string; args: unknown }[] = [];
let shouldFail = false;
vi.mock("@/lib/ipc", () => ({
	call: vi.fn(async (cmd: string, args: unknown) => {
		calls.push({ cmd, args });
		if (shouldFail) throw { code: "Db", params: {} };
		return { updatedAt: 1 };
	}),
}));

import { emptySlots } from "@/lib/deck-ops";
import { startAutosave, useDeck } from "@/stores/deck-store";

function testDeck(): Deck {
	return {
		id: "d1",
		name: "Prueba",
		decklistText: "",
		cards: [],
		settings: {} as Deck["settings"],
		defaultBack: null,
		schemaVersion: 1,
	};
}

describe("store del deck", () => {
	let stop: () => void;
	beforeEach(() => {
		vi.useFakeTimers();
		calls.length = 0;
		shouldFail = false;
		useDeck.getState().cargar(testDeck());
		stop = startAutosave(800);
	});
	afterEach(() => {
		stop();
		vi.useRealTimers();
	});

	it("cinco cambios rápidos se guardan una sola vez", async () => {
		for (let i = 0; i < 5; i++) useDeck.getState().setCartas((c) => [...c, ...emptySlots(1)]);
		expect(useDeck.getState().guardado).toBe("dirty");
		await vi.advanceTimersByTimeAsync(799);
		expect(calls).toHaveLength(0);
		await vi.advanceTimersByTimeAsync(1);
		expect(calls).toHaveLength(1);
		expect((calls[0].args as { deck: Deck }).deck.cards).toHaveLength(5);
		expect(useDeck.getState().guardado).toBe("saved");
	});

	it("deshacer tres veces vuelve al estado exacto y rehacer lo repone", () => {
		const s = useDeck.getState;
		s().setCartas((c) => [...c, ...emptySlots(1)]);
		const after1 = s().deck?.cards;
		s().setCartas((c) => [...c, ...emptySlots(1)]);
		s().setCartas((c) => [...c, ...emptySlots(1)]);
		s().setCartas((c) => [...c, ...emptySlots(1)]);
		s().deshacer();
		s().deshacer();
		s().deshacer();
		expect(s().deck?.cards).toBe(after1);
		s().rehacer();
		expect(s().deck?.cards).toHaveLength(2);
		// Un cambio nuevo borra lo que se podía rehacer.
		s().setCartas((c) => c.slice(0, 1));
		expect(s().futuro).toHaveLength(0);
	});

	it("si falla el guardado queda en error y reintenta con el siguiente cambio", async () => {
		shouldFail = true;
		useDeck.getState().setCartas((c) => [...c, ...emptySlots(1)]);
		await vi.advanceTimersByTimeAsync(800);
		expect(useDeck.getState().guardado).toBe("error");
		shouldFail = false;
		useDeck.getState().setCartas((c) => [...c, ...emptySlots(1)]);
		await vi.advanceTimersByTimeAsync(800);
		expect(useDeck.getState().guardado).toBe("saved");
		expect(calls).toHaveLength(2);
	});

	it("los cambios sin historial se guardan pero no se deshacen", async () => {
		useDeck.getState().setSinHistorial({ name: "Nuevo nombre" });
		expect(useDeck.getState().pasado).toHaveLength(0);
		await vi.advanceTimersByTimeAsync(800);
		expect((calls[0].args as { deck: Deck }).deck.name).toBe("Nuevo nombre");
	});
});
