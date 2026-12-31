import { create } from "zustand";
import type { TableView } from "@/bindings/TableView";
import { useUi } from "@/stores/ui-store";
import { playSound } from "../sounds";
import {
	type Braking,
	braking,
	brakingAngle,
	brakingSteps,
	isGameNotStarted,
	type Sector,
	SPIN_SPEED,
} from "./math";

/** How long the result stays on show before opening the table, in ms. */
const PAUSE_MS = 1100;

export type SpinStop = {
	/** Who starts (Rust has decided it). */
	winner: number;
	/** Whether it is me (over the network; in a local game the name is said). */
	mine: boolean;
	/** When it started braking (`performance.now()`). */
	starter: number;
	braked: Braking;
};

export type Spin = {
	sectors: Sector[];
	/** When it started spinning (`performance.now()`). */
	start: number;
	/** The person asked for less motion: the wheel does not spin, it only shows the result. */
	still: boolean;
	stop: SpinStop | null;
	stopped: boolean;
};

/**
 * **The who-starts roulette.** It only shows a result that is already decided
 * (`table_engine::setup::initialize`, `turn.first`), like the dice: it spins while
 * the table is being prepared and, when the first view arrives, brakes on
 * whoever it should. The timers live here and not in the component: even if the
 * "Play" tab is not visible, the table opens all the same.
 */
export const useRoulette = create<{ rotation: Spin | null }>(() => ({ rotation: null }));

let timer: number | null = null;
let onFinish: (() => void) | null = null;

const prefersReducedMotion = () =>
	typeof window.matchMedia === "function" &&
	window.matchMedia("(prefers-reduced-motion: reduce)").matches;

const newSpin = (sectors: Sector[]): Spin => ({
	sectors: sectors,
	start: performance.now(),
	still: prefersReducedMotion(),
	stop: null,
	stopped: false,
});

/** The wheel's angle at this moment. */
export function angleOf(g: Spin, now: number): number {
	if (g.stop) return brakingAngle(g.stop.braked, now - g.stop.starter);
	return g.still ? 0 : (SPIN_SPEED * (now - g.start)) / 1000;
}

const turned = (degrees: number) => `rotate(${degrees}deg)`;

/**
 * Sets the wheel in motion and returns how to stop it. 🛑 The browser's animation moves it, outside
 * the main thread: that one is busy while the table is being set up (a whole view arrives, the board
 * is mounted), and a wheel moved from there stood still with it. It follows the same clock as
 * `angleOf`, so going from spinning to braking does not jump even if it is launched late.
 */
export function moveWheel(wheel: HTMLElement, g: Spin): () => void {
	const braked = g.stop?.braked;
	wheel.style.transform = turned(braked ? braked.target : 0);
	if (g.still || braked?.ms === 0) return () => {};
	const motion = braked
		? wheel.animate(
				brakingSteps(braked).map((a) => ({ transform: turned(a) })),
				{ duration: braked.ms },
			)
		: wheel.animate([{ transform: turned(0) }, { transform: turned(360) }], {
				duration: 360_000 / SPIN_SPEED,
				iterations: Number.POSITIVE_INFINITY,
			});
	motion.startTime = g.stop ? g.stop.starter : g.start;
	return () => motion.cancel();
}

const isEnabled = () => useUi.getState().table.startingRoulette;

/** Should the roulette be shown with this view? Turned off in Settings, never (the draw is the same). */
export function needsRoulette(v: Pick<TableView, "players" | "general">): boolean {
	return isEnabled() && isGameNotStarted(v);
}

/**
 * Starts spinning, while who starts is unknown. Only with real players:
 * solitaire has one seat (the ghosts are not players) and draws nothing.
 */
export function startSpin(sectors: Sector[]) {
	if (sectors.length < 2 || !isEnabled()) return;
	close();
	useRoulette.setState({ rotation: newSpin(sectors) });
}

/**
 * Brakes on `winner` (if it was not spinning, it starts now). Resolves once the
 * result has been seen: the caller opens the table and then calls `close`.
 */
export function stop(winner: number, sectors: Sector[], mine: boolean): Promise<void> {
	const before = useRoulette.getState().rotation;
	const spin = before ? { ...before, sectors: sectors } : newSpin(sectors);
	const now = performance.now();
	const i = Math.max(
		0,
		sectors.findIndex((s) => s.id === winner),
	);
	const f = braking(angleOf(spin, now), i, sectors.length, Math.random());
	const plan = spin.still ? { ...f, from: f.target, ms: 0 } : f;
	useRoulette.setState({
		rotation: { ...spin, stop: { winner: winner, mine: mine, starter: now, braked: plan } },
	});
	return new Promise((resolve) => {
		onFinish = resolve;
		timer = window.setTimeout(() => {
			const g = useRoulette.getState().rotation;
			if (g) useRoulette.setState({ rotation: { ...g, stopped: true } });
			playSound(mine ? "yourTurn" : "turn");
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
	useRoulette.setState({ rotation: null });
}
