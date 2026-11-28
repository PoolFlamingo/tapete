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

/** How long the result stays on show before opening the table, in ms. */
const PAUSE_MS = 1100;

export type SpinStop = {
	/** Who starts (Rust has decided it). */
	ganador: number;
	/** Whether it is me (over the network; in a local game the name is said). */
	mio: boolean;
	/** When it started braking (`performance.now()`). */
	empieza: number;
	frenado: Braking;
};

export type Spin = {
	sectores: Sector[];
	/** When it started spinning (`performance.now()`). */
	inicio: number;
	/** The person asked for less motion: the wheel does not spin, it only shows the result. */
	calma: boolean;
	parada: SpinStop | null;
	parado: boolean;
};

/**
 * **The who-starts roulette.** It only shows a result that is already decided
 * (`mesa::setup::initialize`, `turno.primero`), like the dice: it spins while
 * the table is being prepared and, when the first view arrives, brakes on
 * whoever it should. The timers live here and not in the component: even if the
 * "Play" tab is not visible, the table opens all the same.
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

/** The wheel's angle at this moment. */
export function angleOf(g: Spin, now: number): number {
	if (g.parada) return brakingAngle(g.parada.frenado, now - g.parada.empieza);
	return g.calma ? 0 : (SPIN_SPEED * (now - g.inicio)) / 1000;
}

const isEnabled = () => useUi.getState().mesa.ruletaEmpieza;

/** Should the roulette be shown with this view? Turned off in Settings, never (the draw is the same). */
export function needsRoulette(v: Pick<TableView, "jugadores" | "general">): boolean {
	return isEnabled() && isGameNotStarted(v);
}

/**
 * Starts spinning, while who starts is unknown. Only with real players:
 * solitaire has one seat (the ghosts are not players) and draws nothing.
 */
export function startSpin(sectors: Sector[]) {
	if (sectors.length < 2 || !isEnabled()) return;
	close();
	useRoulette.setState({ giro: newSpin(sectors) });
}

/**
 * Brakes on `winner` (if it was not spinning, it starts now). Resolves once the
 * result has been seen: the caller opens the table and then calls `close`.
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

/** Removes the roulette (the table was already opened, or it could not start). */
export function close() {
	if (timer !== null) window.clearTimeout(timer);
	timer = null;
	const end = onFinish;
	onFinish = null;
	end?.();
	useRoulette.setState({ giro: null });
}
