import { create } from "zustand";
import type { TableView } from "@/bindings/TableView";
import { useUi } from "@/stores/ui-store";
import { playSound } from "../sounds";
import {
	type Braking,
	braking,
	brakingAngle,
	isGameNotStarted,
	type Sector,
	SPIN_SPEED,
} from "./math";

/** Lo que se queda enseñando el resultado antes de abrir la mesa, en ms. */
const PAUSE_MS = 1100;

export type SpinStop = {
	/** Quién empieza (lo ha decidido Rust). */
	ganador: number;
	/** Si soy yo (en red; en una partida local se dice el nombre). */
	mio: boolean;
	/** Cuándo empezó a frenar (`performance.now()`). */
	empieza: number;
	frenado: Braking;
};

export type Spin = {
	sectores: Sector[];
	/** Cuándo empezó a girar (`performance.now()`). */
	inicio: number;
	/** La persona pidió menos movimiento: la rueda no gira, solo enseña el resultado. */
	calma: boolean;
	parada: SpinStop | null;
	parado: boolean;
};

/**
 * **La ruleta de quién empieza.** Solo enseña un resultado que ya está decidido
 * (`mesa::preparar::iniciar`, `turno.primero`), como los dados: gira mientras
 * se prepara la mesa y, cuando llega la primera vista, frena en quien toca.
 * Los temporizadores viven aquí y no en el componente: aunque la pestaña «Jugar»
 * no esté a la vista, la mesa se abre igual.
 */
export const useRoulette = create<{ giro: Spin | null }>(() => ({ giro: null }));

let timer: number | null = null;
let onFinish: (() => void) | null = null;

const prefersReducedMotion = () =>
	typeof window.matchMedia === "function" &&
	window.matchMedia("(prefers-reduced-motion: reduce)").matches;

const newSpin = (sectors: Sector[]): Spin => ({
	sectores: sectors,
	inicio: performance.now(),
	calma: prefersReducedMotion(),
	parada: null,
	parado: false,
});

/** El ángulo de la rueda en este momento. */
export function angleOf(g: Spin, now: number): number {
	if (g.parada) return brakingAngle(g.parada.frenado, now - g.parada.empieza);
	return g.calma ? 0 : (SPIN_SPEED * (now - g.inicio)) / 1000;
}

const isEnabled = () => useUi.getState().mesa.ruletaEmpieza;

/** ¿Hay que enseñar la ruleta con esta vista? Apagada en Ajustes, nunca (el sorteo es el mismo). */
export function needsRoulette(v: Pick<TableView, "jugadores" | "general">): boolean {
	return isEnabled() && isGameNotStarted(v);
}

/**
 * Empieza a girar, mientras no se sepa quién empieza. Solo con jugadores de verdad:
 * el solitario tiene un asiento (los fantasmas no son jugadores) y no sortea nada.
 */
export function startSpin(sectors: Sector[]) {
	if (sectors.length < 2 || !isEnabled()) return;
	close();
	useRoulette.setState({ giro: newSpin(sectors) });
}

/**
 * Frena en `ganador` (si no giraba, empieza ahora). Se cumple cuando ya se ha
 * visto el resultado: quien llama abre la mesa y luego llama a `cerrar`.
 */
export function stop(winner: number, sectors: Sector[], mine: boolean): Promise<void> {
	const before = useRoulette.getState().giro;
	const spin = before ? { ...before, sectores: sectors } : newSpin(sectors);
	const now = performance.now();
	const i = Math.max(
		0,
		sectors.findIndex((s) => s.id === winner),
	);
	const f = braking(angleOf(spin, now), i, sectors.length, Math.random());
	const plan = spin.calma ? { ...f, desde: f.objetivo, ms: 0 } : f;
	useRoulette.setState({
		giro: { ...spin, parada: { ganador: winner, mio: mine, empieza: now, frenado: plan } },
	});
	return new Promise((resolve) => {
		onFinish = resolve;
		timer = window.setTimeout(() => {
			const g = useRoulette.getState().giro;
			if (g) useRoulette.setState({ giro: { ...g, parado: true } });
			playSound(mine ? "tuTurno" : "turno");
			timer = window.setTimeout(() => {
				timer = null;
				onFinish = null;
				resolve();
			}, PAUSE_MS);
		}, plan.ms);
	});
}

/** Quita la ruleta (ya se abrió la mesa, o no se pudo empezar). */
export function close() {
	if (timer !== null) window.clearTimeout(timer);
	timer = null;
	const end = onFinish;
	onFinish = null;
	end?.();
	useRoulette.setState({ giro: null });
}
