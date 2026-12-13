import { create } from "zustand";
import type { Change } from "@/bindings/Change";
import type { Event } from "@/bindings/Event";
import type { PlanarFace } from "@/bindings/PlanarFace";
import { type DieType, diceForRoll } from "./geometry";

/**
 * **The rolls being shown** (dice, coins, planar die), queued: each random event
 * arriving in a patch is painted in the dice layer (`layer.tsx`), one roll after
 * another.
 */

/** At most this many pieces are painted; the result comes out in full anyway. */
export const MAX_PIECES = 20;

export type RollPiece =
	| { shape: "die"; kind: DieType; value: number; tens?: boolean }
	| { shape: "coin"; face: boolean }
	| { shape: "planar"; face: PlanarFace };

export type DiceRoll = {
	/** The event's `seq`. */
	id: number;
	/** Who rolled (for the color); `null`, the table. */
	actor: number | null;
	seed: number;
	pieces: RollPiece[];
	/** The engine's change: what is read at the end, in large (`RandomResult`). */
	change: RandomChange;
};

export type RandomChange = Extract<
	Change,
	{ type: "dice" } | { type: "coins" } | { type: "planarDie" }
>;

/** The roll to paint for an event, or `null` if it is not a random one. */
export function rollFrom(ev: Event): DiceRoll | null {
	const c = ev.change;
	const actor = ev.actor.type === "player" ? ev.actor.id : null;
	switch (c.type) {
		case "dice":
			return {
				id: ev.seq,
				actor,
				seed: c.animationSeed,
				pieces: c.rolls
					.flatMap((t) =>
						diceForRoll(t.faces, t.value).map((d) => ({ shape: "die" as const, ...d })),
					)
					.slice(0, MAX_PIECES),
				change: c,
			};
		case "coins":
			return {
				id: ev.seq,
				actor,
				seed: c.animationSeed,
				// Several coins at once (Yusri), all of them; with "until you lose", the last batch
				// (the one that lost).
				pieces: (c.untilLost ? c.coinFlips.slice(-1) : c.coinFlips)
					.flat()
					.slice(0, MAX_PIECES)
					.map((face) => ({ shape: "coin" as const, face })),
				change: c,
			};
		case "planarDie":
			return {
				id: ev.seq,
				actor,
				seed: c.animationSeed,
				pieces: [{ shape: "planar", face: c.face }],
				change: c,
			};
		default:
			return null;
	}
}

type RollQueue = {
	rolls: DiceRoll[];
	enqueue: (ev: Event) => void;
	/** Removes the first one (already shown). */
	next: () => void;
	empty: () => void;
};

export const useDice = create<RollQueue>((set) => ({
	rolls: [],
	enqueue: (ev) => {
		const t = rollFrom(ev);
		// At most three waiting: if rolling very fast, the ones in between are surplus.
		if (t)
			set((s) => ({
				rolls: [...s.rolls.slice(0, 1), ...[...s.rolls.slice(1), t].slice(-2)],
			}));
	},
	next: () => set((s) => ({ rolls: s.rolls.slice(1) })),
	empty: () => set({ rolls: [] }),
}));
