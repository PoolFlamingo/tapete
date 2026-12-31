import { create } from "zustand";
import type { CardId } from "@/bindings/CardId";
import { useTable } from "@/stores/table-store";
import { destination, moveCards, perform, positions } from "./actions";
import { deathsOf } from "./combat-logic";
import type { PassQuestion } from "./ghosts/attack";

/**
 * **What is left to decide of a combat** (screen only): the deaths the player has set aside
 * (regenerate, a late indestructible…), by their key, and what is asked before passing the turn in
 * a game with ghosts that fight.
 */
export const useCombatLeft = create<{
	dismissed: string | null;
	question: PassQuestion | null;
}>(() => ({ dismissed: null, question: null }));

/** Sends to the graveyard what would die; of a pile of tokens, only one. */
export async function buryDead(ids: CardId[]): Promise<boolean> {
	const { whole, fromPile } = deathsOf(ids, useTable.getState().cards);
	for (const pile of fromPile) {
		if (!(await perform({ type: "swapPile", pile, delta: -1 }))) return false;
	}
	if (whole.length > 0) {
		if (!(await moveCards(whole, destination("graveyard", positions.top)))) return false;
	}
	// The pile it came from is still on the battlefield: it is not asked for again.
	if (fromPile.length > 0) useCombatLeft.setState({ dismissed: ids.join(",") });
	return true;
}
