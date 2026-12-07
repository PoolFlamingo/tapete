import { create } from "zustand";
import type { PlayerId } from "@/bindings/PlayerId";
import { onEffect } from "./effects";

/**
 * **How someone got to their life** (screen only). Every life change that reaches the screen in a
 * patch is noted here, with who did it, in which turn and the number it left: the same
 * changes the pill of the life shows (`effects.ts`), so a drain, commander damage, life to
 * everyone or shared life are all there without the screen knowing how each one adds up.
 *
 * Why not rebuilt from the log: the log says what was asked, not what the engine ended up changing
 * in each life (the team's shared life, who a drain reaches). A full view (reconnecting, undoing,
 * another game) starts the list again from that turn, and it says so («Since turn N»).
 */
export type LifeEntry = {
	seq: number;
	turn: number | null;
	actor: PlayerId | null;
	delta: number;
	total: number;
};

/** How many changes are kept per player (a long game does not grow without end). */
export const MAX_ENTRIES = 300;

type State = {
	byPlayer: Record<PlayerId, LifeEntry[]>;
	/** The turn the list starts at: before it, nothing is known. */
	since: number | null;
};

export const useLifeHistory = create<State>(() => ({ byPlayer: {}, since: null }));

/** Starts again (a full view arrived), from this turn. */
export function resetLifeHistory(turn: number | null) {
	useLifeHistory.setState({ byPlayer: {}, since: turn });
}

export function pushLife(player: PlayerId, entry: LifeEntry) {
	useLifeHistory.setState((s) => {
		const list = [...(s.byPlayer[player] ?? []), entry];
		if (list.length > MAX_ENTRIES) list.splice(0, list.length - MAX_ENTRIES);
		return { byPlayer: { ...s.byPlayer, [player]: list } };
	});
}

/** Whether to say that the list does not start at the beginning of the game. */
export function isPartial(since: number | null): boolean {
	return since !== null && since > 1;
}

onEffect((e) => {
	if (e.kind !== "life") return;
	pushLife(e.player, {
		seq: e.seq,
		turn: e.turn,
		actor: e.actor,
		delta: e.delta,
		total: e.total,
	});
});
