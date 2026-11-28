import { create } from "zustand";
import type { Deck } from "@/bindings/Deck";
import type { PagePlan } from "@/bindings/PagePlan";
import { call } from "@/lib/ipc";
import { useDeck } from "./deck-store";

/**
 * **The open deck's page plan**, calculated in Rust (`compute_page_plan`). The preview and the
 * footer read it from here; nobody recalculates positions in TypeScript.
 *
 * It is requested 100 ms after the last change to cards or settings. If responses arrive out of
 * order, the one for the last request wins.
 */
type PlanStore = {
	plan: PagePlan | null;
	error: unknown;
	/** The deck it was calculated with (to know which card each slot belongs to). */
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
		// A different deck is painted without waiting.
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
