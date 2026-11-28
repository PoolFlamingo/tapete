import type { Milestone } from "@/bindings/Milestone";

/**
 * **Cuentas de la línea de tiempo de la repetición** (H3): a dónde llevan
 * «turno anterior» y «siguiente» y cuánto se espera entre dos eventos al
 * reproducir. Qué partida hay en cada punto lo calcula Rust.
 */

/** Las velocidades de reproducción. */
export const SPEEDS = [0.5, 1, 2, 4, 8] as const;

/** Lo máximo que se espera entre dos eventos a velocidad 1, en ms. */
export const MAX_WAIT_MS = 1_500;
/** Y lo mínimo, para que dé tiempo a ver cómo se mueven las cartas. */
export const MIN_WAIT_MS = 400;
/** Cuántos puntos como mucho se animan de una vez; un salto mayor se hace sin mover nada. */
export const ANIMATABLE_JUMP = 3;

/**
 * Cuánto esperar antes del siguiente evento: el hueco real entre los dos,
 * acotado y dividido por la velocidad (sin horas en el primero).
 */
export function pauseBetween(
	before: number | undefined,
	after: number | undefined,
	speed: number,
): number {
	const gap = before === undefined || after === undefined ? 0 : Math.max(0, after - before);
	const base = Math.min(MAX_WAIT_MS, Math.max(MIN_WAIT_MS, gap));
	return Math.round(base / Math.max(0.1, speed));
}

/** El principio del turno anterior al punto `pos` (0 si no hay). */
export function previousMilestone(milestones: readonly Milestone[], pos: number): number {
	for (let i = milestones.length - 1; i >= 0; i--) {
		const h = milestones[i];
		if (h && h.pos < pos) return h.pos;
	}
	return 0;
}

/** El principio del turno siguiente a `pos` (el final si no hay). */
export function nextMilestone(
	milestones: readonly Milestone[],
	pos: number,
	total: number,
): number {
	return milestones.find((h) => h.pos > pos)?.pos ?? total;
}

/**
 * Cuánto dura el desplazamiento de las cartas al pasar de `desde` a `hasta`
 * (en ms; 0: sin animar). Rust solo manda la partida de cada punto, no el
 * movimiento de por medio: entre dos puntos seguidos las cartas se deslizan,
 * y es algo menos que la espera mínima a esa velocidad para que acabe antes
 * del siguiente.
 */
export function moveDuration(start: number, to: number, speed: number): number {
	const jump = Math.abs(to - start);
	if (jump === 0 || jump > ANIMATABLE_JUMP) return 0;
	return Math.max(40, Math.round((MIN_WAIT_MS * 0.9) / Math.max(0.1, speed)));
}

/**
 * Los eventos que trae de más la vista nueva respecto a la anterior, si es un
 * paso corto hacia delante (`max` o menos): es lo que "acaba de pasar" y tiene
 * que sonar y verse. Atrás, en un salto o sin relación con la anterior, ninguno.
 */
export function newEvents<E extends { seq: number }>(
	before: readonly E[],
	after: readonly E[],
	max = ANIMATABLE_JUMP,
): E[] {
	const last = before[before.length - 1]?.seq;
	let start = 0;
	if (last !== undefined) {
		const i = after.map((e) => e.seq).lastIndexOf(last);
		if (i < 0) return [];
		start = i + 1;
	}
	const added = after.slice(start);
	return added.length > max ? [] : added;
}
