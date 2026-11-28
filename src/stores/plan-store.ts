import { create } from "zustand";
import type { Deck } from "@/bindings/Deck";
import type { PagePlan } from "@/bindings/PagePlan";
import { call } from "@/lib/ipc";
import { useDeck } from "./deck-store";

/**
 * **El plan de páginas del deck abierto**, calculado en Rust
 * (`compute_page_plan`). La vista previa y el pie lo leen de aquí; nadie
 * recalcula posiciones en TypeScript.
 *
 * Se pide 100 ms después del último cambio de cartas o ajustes. Si llegan
 * respuestas desordenadas, gana la de la última petición.
 */
type PlanStore = {
	plan: PagePlan | null;
	error: unknown;
	/** El deck con el que se calculó (para saber de qué carta es cada casilla). */
	deDeck: Deck | null;
};

export const usePlan = create<PlanStore>(() => ({ plan: null, error: null, deDeck: null }));

export function startPlan(delayMs = 100): () => void {
	let timer: ReturnType<typeof setTimeout> | null = null;
	let requestSeq = 0;

	const fetchNow = async () => {
		const deck = useDeck.getState().deck;
		if (!deck) {
			usePlan.setState({ plan: null, error: null, deDeck: null });
			return;
		}
		const mine = ++requestSeq;
		try {
			const plan = await call("compute_page_plan", { deck });
			if (mine === requestSeq) usePlan.setState({ plan, error: null, deDeck: deck });
		} catch (error) {
			if (mine === requestSeq) usePlan.setState({ error });
		}
	};

	const schedule = (immediate: boolean) => {
		if (timer) clearTimeout(timer);
		timer = setTimeout(
			() => {
				timer = null;
				void fetchNow();
			},
			immediate ? 0 : delayMs,
		);
	};

	const stop = useDeck.subscribe((s, before) => {
		const d = s.deck;
		const a = before.deck;
		if (d === a) return;
		// Un deck distinto se pinta sin esperar.
		if (!d || !a || d.id !== a.id) return schedule(true);
		if (d.cards !== a.cards || d.settings !== a.settings || d.defaultBack !== a.defaultBack)
			schedule(false);
	});
	schedule(true);

	return () => {
		stop();
		if (timer) clearTimeout(timer);
	};
}
