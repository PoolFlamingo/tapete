import { create } from "zustand";
import type { Change } from "@/bindings/Change";
import type { Event } from "@/bindings/Event";
import type { PlanarFace } from "@/bindings/PlanarFace";
import { type DieType, diceForRoll } from "./geometry";

/**
 * **Las tiradas que se están enseñando** (dados, monedas, dado planar), en
 * cola: cada evento de azar que llega en un parche se pinta en la capa de
 * los dados (`capa.tsx`), una tirada tras otra.
 */

/** Como mucho se pintan estas piezas; el resultado sale entero igualmente. */
export const MAX_PIECES = 20;

export type RollPiece =
	| { forma: "dado"; tipo: DieType; valor: number; decenas?: boolean }
	| { forma: "moneda"; cara: boolean }
	| { forma: "planar"; cara: PlanarFace };

export type DiceRoll = {
	/** El `seq` del evento. */
	id: number;
	/** Quién tiró (para el color); `null`, la mesa. */
	actor: number | null;
	semilla: number;
	piezas: RollPiece[];
	/** El cambio del motor: lo que se lee al final, en grande (`ResultadoAzar`). */
	cambio: RandomChange;
};

export type RandomChange = Extract<
	Change,
	{ tipo: "dados" } | { tipo: "monedas" } | { tipo: "dadoPlanar" }
>;

/** La tirada que hay que pintar de un evento, o `null` si no es de azar. */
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
				// Se pinta la última tanda (con «hasta perder», la que perdió).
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
	/** Quita la primera (ya enseñada). */
	siguiente: () => void;
	vaciar: () => void;
};

export const useDice = create<RollQueue>((set) => ({
	tiradas: [],
	encolar: (ev) => {
		const t = rollFrom(ev);
		// Como mucho tres en espera: si se tira muy deprisa, las de en medio sobran.
		if (t)
			set((s) => ({
				tiradas: [...s.tiradas.slice(0, 1), ...[...s.tiradas.slice(1), t].slice(-2)],
			}));
	},
	siguiente: () => set((s) => ({ tiradas: s.tiradas.slice(1) })),
	vaciar: () => set({ tiradas: [] }),
}));
