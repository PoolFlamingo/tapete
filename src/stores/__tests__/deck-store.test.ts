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

describe("deck store", () => {
	let stop: () => void;
	beforeEach(() => {
		vi.useFakeTimers();
		calls.length = 0;
		shouldFail = false;
		useDeck.getState().load(testDeck());
		stop = startAutosave(800);
	});
	afterEach(() => {
		stop();
		vi.useRealTimers();
	});

	it("five quick changes are saved only once", async () => {
		for (let i = 0; i < 5; i++) useDeck.getState().setCards((c) => [...c, ...emptySlots(1)]);
		expect(useDeck.getState().saved).toBe("dirty");
		await vi.advanceTimersByTimeAsync(799);
		expect(calls).toHaveLength(0);
		await vi.advanceTimersByTimeAsync(1);
		expect(calls).toHaveLength(1);
		expect((calls[0].args as { deck: Deck }).deck.cards).toHaveLength(5);
		expect(useDeck.getState().saved).toBe("saved");
	});

	it("undoing three times returns to the exact state and redo puts it back", () => {
		const s = useDeck.getState;
		s().setCards((c) => [...c, ...emptySlots(1)]);
		const after1 = s().deck?.cards;
		s().setCards((c) => [...c, ...emptySlots(1)]);
		s().setCards((c) => [...c, ...emptySlots(1)]);
		s().setCards((c) => [...c, ...emptySlots(1)]);
		s().undo();
		s().undo();
		s().undo();
		expect(s().deck?.cards).toBe(after1);
		s().redo();
		expect(s().deck?.cards).toHaveLength(2);
		// A new change clears what could be redone.
		s().setCards((c) => c.slice(0, 1));
		expect(s().future).toHaveLength(0);
	});

	it("if saving fails it stays in error and retries with the next change", async () => {
		shouldFail = true;
		useDeck.getState().setCards((c) => [...c, ...emptySlots(1)]);
		await vi.advanceTimersByTimeAsync(800);
		expect(useDeck.getState().saved).toBe("error");
		shouldFail = false;
		useDeck.getState().setCards((c) => [...c, ...emptySlots(1)]);
		await vi.advanceTimersByTimeAsync(800);
		expect(useDeck.getState().saved).toBe("saved");
		expect(calls).toHaveLength(2);
	});

	it("changes without history are saved but not undone", async () => {
		useDeck.getState().setWithoutHistory({ name: "Nuevo nombre" });
		expect(useDeck.getState().past).toHaveLength(0);
		await vi.advanceTimersByTimeAsync(800);
		expect((calls[0].args as { deck: Deck }).deck.name).toBe("Nuevo nombre");
	});
});
