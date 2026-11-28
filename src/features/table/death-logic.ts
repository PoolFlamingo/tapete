import type { Cause } from "@/bindings/Cause";
import type { PlayerId } from "@/bindings/PlayerId";

/**
 * **Muertes y «de quién fue el daño»** (G8). La cuenta de quién está fuera la
 * hace Rust (`mesa::fuera_de_juego`, que llega en `VistaJugador`); aquí solo
 * lo que decide qué preguntar a quién y qué se apunta por defecto. Nada de
 * reglas.
 */

/** Lo que se espera a que el afectado confirme antes de que otro pueda apuntarlo, en ms. */
export const LOG_WAIT_MS = 15_000;
/** Daño a partir del cual se pregunta de quién fue. */
export const MIN_DAMAGE = 5;
/** Lo que espera la pregunta a que llegue más daño antes de hacerse, en ms. */
export const DAMAGE_SETTLE_MS = 1_200;
/** Lo que dura la pregunta sin contestar, en ms. */
export const PROMPT_MS = 12_000;

/** Una clave que cambia cuando cambia el motivo (para volver a preguntar). */
export function causeKey(c: Cause): string {
	return c.tipo === "comandante" ? `comandante:${c.carta}` : c.tipo;
}

/**
 * A quién se apunta como autor de la muerte si nadie dice otra cosa: el dueño
 * del comandante (si fue por comandante), quien se dijo que hizo el último
 * daño y, si no, el jugador del turno. `null`: nadie en concreto.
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
 * Si hay que preguntar de quién fue el daño: mucho (`DANO_MINIMO` o más) a
 * alguien que se puede contestar por él, en el turno de otro que sigue en
 * la partida, y con alguien más a quien culpar.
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

/** Lo que se ha perdido de vida entre dos lecturas (0 si subió). */
export function lifeLost(before: number, now: number): number {
	return Math.max(0, before - now);
}

/** Lo que se espera a que vuelva quien juega el turno antes de poder saltarlo, en ms. */
export const SKIP_WAIT_MS = 30_000;

/** El siguiente asiento que sigue en la partida después de `activo` (el que puede saltar su turno). */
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

/** Los segundos que lleva ausente quien se supo ausente hace `haceMs` en `visto`. */
export function secondsAbsent(agoMs: number, seen: number, now: number): number {
	return Math.max(0, Math.floor((agoMs + Math.max(0, now - seen)) / 1000));
}
