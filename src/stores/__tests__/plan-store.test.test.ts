import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import type { Deck } from "@/bindings/Deck";

type PendingCall = { deck: Deck; resolver: (p: unknown) => void; rechazar: (e: unknown) => void };
const pending: PendingCall[] = [];
vi.mock("@/lib/ipc", () => ({
	call: vi.fn(
		(_cmd: string, args: { deck: Deck }) =>
			new Promise((resolve, reject) =>
				pending.push({ deck: args.deck, resolver: resolve, rechazar: reject }),
			),
	),
}));

import { emptySlots } from "@/lib/deck-ops";
import { useDeck } from "@/stores/deck-store";
import { startPlan, usePlan } from "@/stores/plan-store";

function makeDeck(id = "d1"): Deck {
	return {
		id,
		name: "Prueba",
		decklistText: "",
		cards: [],
		settings: {} as Deck["settings"],
		defaultBack: null,
		schemaVersion: 1,
	};
}

const plan = (n: number) => ({ pages: n }) as never;

describe("page plan", () => {
	let stop: () => void;
	beforeEach(() => {
		vi.useFakeTimers();
		pending.length = 0;
		useDeck.setState({ deck: null });
		usePlan.setState({ plan: null, error: null, deDeck: null });
	});
	afterEach(() => {
		stop?.();
		vi.useRealTimers();
	});

	it("on start it requests the plan right away", async () => {
		useDeck.getState().cargar(makeDeck());
		stop = startPlan(100);
		await vi.advanceTimersByTimeAsync(0);
		expect(pending).toHaveLength(1);
		pending[0].resolver(plan(1));
		await vi.advanceTimersByTimeAsync(0);
		expect(usePlan.getState().plan).toEqual(plan(1));
		expect(usePlan.getState().deDeck).toBe(pending[0].deck);
	});

	it("without a deck, leaves the plan empty and requests nothing", async () => {
		usePlan.setState({ plan: plan(9) });
		stop = startPlan(100);
		await vi.advanceTimersByTimeAsync(0);
		expect(pending).toHaveLength(0);
		expect(usePlan.getState().plan).toBeNull();
	});

	it("many changes in a row request only once, 100 ms after the last", async () => {
		useDeck.getState().cargar(makeDeck());
		stop = startPlan(100);
		await vi.advanceTimersByTimeAsync(0);
		pending.length = 0;
		for (let i = 0; i < 5; i++) {
			useDeck.getState().setCartas((c) => [...c, ...emptySlots(1)]);
			await vi.advanceTimersByTimeAsync(50);
		}
		expect(pending).toHaveLength(0);
		await vi.advanceTimersByTimeAsync(50);
		expect(pending).toHaveLength(1);
		expect(pending[0].deck.cards).toHaveLength(5);
	});

	it("a different deck is requested without waiting", async () => {
		useDeck.getState().cargar(makeDeck("a"));
		stop = startPlan(100);
		await vi.advanceTimersByTimeAsync(0);
		pending.length = 0;
		useDeck.getState().cargar(makeDeck("b"));
		await vi.advanceTimersByTimeAsync(0);
		expect(pending).toHaveLength(1);
		expect(pending[0].deck.id).toBe("b");
	});

	it("changing only the name does not recalculate", async () => {
		useDeck.getState().cargar(makeDeck());
		stop = startPlan(100);
		await vi.advanceTimersByTimeAsync(0);
		pending.length = 0;
		useDeck.getState().setSinHistorial({ name: "Otro" });
		await vi.advanceTimersByTimeAsync(500);
		expect(pending).toHaveLength(0);
	});

	it("if responses arrive out of order the last request wins", async () => {
		useDeck.getState().cargar(makeDeck());
		stop = startPlan(100);
		await vi.advanceTimersByTimeAsync(0);
		useDeck.getState().setCartas((c) => [...c, ...emptySlots(1)]);
		await vi.advanceTimersByTimeAsync(100);
		expect(pending).toHaveLength(2);
		pending[1].resolver(plan(2));
		await vi.advanceTimersByTimeAsync(0);
		pending[0].resolver(plan(1));
		await vi.advanceTimersByTimeAsync(0);
		expect(usePlan.getState().plan).toEqual(plan(2));
		// An old error does not overwrite the good plan either.
		useDeck.getState().setCartas((c) => [...c, ...emptySlots(1)]);
		await vi.advanceTimersByTimeAsync(100);
		useDeck.getState().setCartas((c) => [...c, ...emptySlots(1)]);
		await vi.advanceTimersByTimeAsync(100);
		pending[3].resolver(plan(4));
		pending[2].rechazar({ code: "Internal", params: {} });
		await vi.advanceTimersByTimeAsync(0);
		expect(usePlan.getState().plan).toEqual(plan(4));
		expect(usePlan.getState().error).toBeNull();
	});

	it("an error keeps the last good plan and stores the error", async () => {
		useDeck.getState().cargar(makeDeck());
		stop = startPlan(100);
		await vi.advanceTimersByTimeAsync(0);
		pending[0].resolver(plan(1));
		await vi.advanceTimersByTimeAsync(0);
		useDeck.getState().setCartas((c) => [...c, ...emptySlots(1)]);
		await vi.advanceTimersByTimeAsync(100);
		pending[1].rechazar({ code: "Internal", params: {} });
		await vi.advanceTimersByTimeAsync(0);
		expect(usePlan.getState().plan).toEqual(plan(1));
		expect(usePlan.getState().error).toEqual({ code: "Internal", params: {} });
	});

	it("stopping cancels what is scheduled and stops listening", async () => {
		useDeck.getState().cargar(makeDeck());
		stop = startPlan(100);
		await vi.advanceTimersByTimeAsync(0);
		pending.length = 0;
		useDeck.getState().setCartas((c) => [...c, ...emptySlots(1)]);
		stop();
		await vi.advanceTimersByTimeAsync(500);
		useDeck.getState().setCartas((c) => [...c, ...emptySlots(1)]);
		await vi.advanceTimersByTimeAsync(500);
		expect(pending).toHaveLength(0);
	});
});
