import { create } from "zustand";
import type { ReplayView } from "@/bindings/ReplayView";

/**
 * Whether a replay is being watched (H3) and where it is. It is Rust's answer (`replay_*`);
 * the table screen swaps its bar for the replay one while there is one.
 */
type State = {
	isActive: ReplayView | null;
	/**
	 * How long (ms) the cards' movement lasts when going to the next point. Rust sends the whole
	 * game of each point, without the movement in between: the screen provides the smoothness. 0:
	 * no animation (a big jump).
	 */
	animateMs: number;
	/** How many unanimated jumps there have been: the cards record again where they are. */
	jumps: number;
	set: (v: ReplayView | null) => void;
	animate: (ms: number) => void;
};

export const useReplay = create<State>((set) => ({
	isActive: null,
	animateMs: 0,
	jumps: 0,
	set: (active) => set(active ? { isActive: active } : { isActive: active, animateMs: 0 }),
	animate: (animateMs) =>
		set((s) => ({ animateMs: animateMs, jumps: animateMs === 0 ? s.jumps + 1 : s.jumps })),
}));
