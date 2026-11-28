import { create } from "zustand";
import type { ReplayView } from "@/bindings/ReplayView";

/**
 * Si se está viendo una repetición (H3) y dónde va. Es la respuesta de Rust
 * (`repeticion_*`); la pantalla de la mesa cambia su barra por la de la
 * repetición mientras haya una.
 */
type State = {
	activa: ReplayView | null;
	/**
	 * Cuánto dura (ms) el desplazamiento de las cartas al pasar al siguiente
	 * punto. Rust manda la partida entera de cada punto, sin el movimiento de
	 * por medio: lo suave lo pone la pantalla. 0: sin animar (un salto grande).
	 */
	animarMs: number;
	/** Cuántos saltos sin animar van: las cartas vuelven a apuntar dónde están. */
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
