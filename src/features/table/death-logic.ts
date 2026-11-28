import type { Cause } from "@/bindings/Cause";
import type { PlayerId } from "@/bindings/PlayerId";

/**
 * **Deaths and "whose damage was it"** (G8). Working out who is out is done by
 * Rust (`mesa::out_of_game`, which arrives in `PlayerView`); here there is only
 * what decides what to ask whom and what is noted by default. No rules at all.
 */

/** How long to wait for the affected player to confirm before another can note it down, in ms. */
export const LOG_WAIT_MS = 15_000;
/** Damage from which it is asked whose it was. */
export const MIN_DAMAGE = 5;
/** How long the question waits for more damage to arrive before being asked, in ms. */
export const DAMAGE_SETTLE_MS = 1_200;
/** How long the question lasts unanswered, in ms. */
export const PROMPT_MS = 12_000;

/** A key that changes when the cause changes (to ask again). */
export function causeKey(c: Cause): string {
	return c.tipo === "comandante" ? `comandante:${c.carta}` : c.tipo;
}

/**
 * Who is credited with the death if nobody says otherwise: the commander's owner
 * (if it was by commander), whoever was said to have dealt the last damage and,
 * otherwise, the turn player. `null`: nobody in particular.
 */
export function defaultEliminator(o: {
	causa: Cause;
	jugador: PlayerId;
	activo: PlayerId;
	ultimoDano: PlayerId | undefined;
	vivos: readonly PlayerId[];
}): PlayerId | null {
	const {
		causa: cause,
		jugador: player,
		activo: active,
		ultimoDano: lastDamage,
		vivos: living,
	} = o;
	if (cause.tipo === "comandante" && cause.de !== player) return cause.de;
	if (lastDamage !== undefined && lastDamage !== player) return lastDamage;
	if (active !== player && living.includes(active)) return active;
	return null;
}

/**
 * Whether to ask whose damage it was: a lot (`MIN_DAMAGE` or more) to someone
 * who can be answered for, on the turn of another who is still in the game, and
 * with someone else to blame.
 */
export function shouldAskDamage(o: {
	total: number;
	jugador: PlayerId;
	activo: PlayerId;
	vivos: readonly PlayerId[];
	controlado: boolean;
	terminada: boolean;
}): boolean {
	const {
		total,
		jugador: player,
		activo: active,
		vivos: living,
		controlado: controlled,
		terminada: finished,
	} = o;
	return (
		!finished &&
		controlled &&
		total >= MIN_DAMAGE &&
		active !== player &&
		living.includes(player) &&
		living.includes(active) &&
		living.length >= 2
	);
}

/** The life lost between two reads (0 if it went up). */
export function lifeLost(before: number, now: number): number {
	return Math.max(0, before - now);
}

/** How long to wait for the turn player to come back before their turn can be skipped, in ms. */
export const SKIP_WAIT_MS = 30_000;

/** The next seat still in the game after `active` (the one who can skip their turn). */
export function nextAlive(
	seats: readonly PlayerId[],
	living: readonly PlayerId[],
	active: PlayerId,
): PlayerId | null {
	const i = seats.indexOf(active);
	if (i < 0) return null;
	for (let k = 1; k < seats.length; k++) {
		const id = seats[(i + k) % seats.length];
		if (id !== undefined && id !== active && living.includes(id)) return id;
	}
	return null;
}

/** The seconds that someone known to be absent `agoMs` ago at `seen` has been away. */
export function secondsAbsent(agoMs: number, seen: number, now: number): number {
	return Math.max(0, Math.floor((agoMs + Math.max(0, now - seen)) / 1000));
}
