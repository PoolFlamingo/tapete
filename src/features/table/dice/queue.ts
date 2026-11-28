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
	| { forma: "dado"; tipo: DieType; valor: number; decenas?: boolean }
	| { forma: "moneda"; cara: boolean }
	| { forma: "planar"; cara: PlanarFace };

export type DiceRoll = {
	/** The event's `seq`. */
	id: number;
	/** Who rolled (for the color); `null`, the table. */
	actor: number | null;
	semilla: number;
	piezas: RollPiece[];
	/** The engine's change: what is read at the end, in large (`RandomResult`). */
	cambio: RandomChange;
};

export type RandomChange = Extract<
	Change,
	{ tipo: "dados" } | { tipo: "monedas" } | { tipo: "dadoPlanar" }
>;

/** The roll to paint for an event, or `null` if it is not a random one. */
export function rollFrom(ev: Event): DiceRoll | null {
	const c = ev.cambio;
	const actor = ev.actor.tipo === "jugador" ? ev.actor.id : null;
	switch (c.tipo) {
		case "dados":
			return {
				id: ev.seq,
				actor,
				semilla: c.semillaAnimacion,
				piezas: c.tiradas
					.flatMap((t) =>
						diceForRoll(t.caras, t.valor).map((d) => ({ forma: "dado" as const, ...d })),
					)
					.slice(0, MAX_PIECES),
				cambio: c,
			};
		case "monedas":
			return {
				id: ev.seq,
				actor,
				semilla: c.semillaAnimacion,
				// The last batch is painted (with "until you lose", the one that lost).
				piezas: (c.lanzamientos.at(-1) ?? [])
					.slice(0, MAX_PIECES)
					.map((face) => ({ forma: "moneda" as const, cara: face })),
				cambio: c,
			};
		case "dadoPlanar":
			return {
				id: ev.seq,
				actor,
				semilla: c.semillaAnimacion,
				piezas: [{ forma: "planar", cara: c.cara }],
				cambio: c,
			};
		default:
			return null;
	}
}

type RollQueue = {
	tiradas: DiceRoll[];
	encolar: (ev: Event) => void;
	/** Removes the first one (already shown). */
	siguiente: () => void;
	vaciar: () => void;
};

export const useDice = create<RollQueue>((set) => ({
	tiradas: [],
	encolar: (ev) => {
		const t = rollFrom(ev);
		// At most three waiting: if rolling very fast, the ones in between are surplus.
		if (t)
			set((s) => ({
				tiradas: [...s.tiradas.slice(0, 1), ...[...s.tiradas.slice(1), t].slice(-2)],
			}));
	},
	siguiente: () => set((s) => ({ tiradas: s.tiradas.slice(1) })),
	vaciar: () => set({ tiradas: [] }),
}));
