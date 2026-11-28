import { create } from "zustand";
import type { ReplayView } from "@/bindings/ReplayView";

/**
 * Whether a replay is being watched (H3) and where it is. It is Rust's answer (`replay_*`);
 * the table screen swaps its bar for the replay one while there is one.
 */
type State = {
	activa: ReplayView | null;
	/**
	 * How long (ms) the cards' movement lasts when going to the next point. Rust sends the whole
	 * game of each point, without the movement in between: the screen provides the smoothness. 0:
	 * no animation (a big jump).
	 */
	animarMs: number;
	/** How many unanimated jumps there have been: the cards record again where they are. */
	saltos: number;
	poner: (v: ReplayView | null) => void;
	animar: (ms: number) => void;
};

export const useReplay = create<State>((set) => ({
	activa: null,
	animarMs: 0,
	saltos: 0,
	poner: (active) => set(active ? { activa: active } : { activa: active, animarMs: 0 }),
	animar: (animateMs) =>
		set((s) => ({ animarMs: animateMs, saltos: animateMs === 0 ? s.saltos + 1 : s.saltos })),
}));
