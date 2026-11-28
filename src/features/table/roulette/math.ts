import type { TableView } from "@/bindings/TableView";

/** Un jugador en la ruleta. */
export type Sector = { id: number; nombre: string; color: string };

/** Cuánto gira mientras se prepara la mesa, en grados por segundo. */
export const SPIN_SPEED = 480;
/** La forma del frenado: cuanto más alta, más tarda en pararse del todo. */
const CURVE = 2.4;
/** Hasta dónde del centro del sector puede quedarse la aguja (no siempre en el centro). */
const SLACK = 0.35;

/** Cómo frena: de `desde` a `objetivo` en `ms`. */
export type Braking = { desde: number; objetivo: number; ms: number };

const modulo = (x: number, m: number) => ((x % m) + m) % m;

/** El centro de un sector, en grados desde arriba y en el sentido de las agujas. */
export function sectorCenter(i: number, n: number): number {
	return ((i + 0.5) * 360) / n;
}

/**
 * El frenado que deja el sector `ganador` bajo la aguja (arriba). Da entre una y
 * dos vueltas más, y la duración sale de la velocidad a la que venía: así la
 * rueda no pega un tirón al pasar de girar a frenar. `azar` (0 a 1) solo mueve
 * la aguja dentro del sector: quién gana lo ha decidido ya Rust.
 */
export function braking(angle: number, winner: number, n: number, random: number): Braking {
	const width = 360 / n;
	const destination = modulo(-sectorCenter(winner, n) + (random * 2 - 1) * SLACK * width, 360);
	const travel = modulo(destination - angle, 360) + 360;
	return {
		desde: angle,
		objetivo: angle + travel,
		ms: ((travel * CURVE) / SPIN_SPEED) * 1000,
	};
}

/** El ángulo a los `ms` de empezar a frenar. */
export function brakingAngle(f: Braking, ms: number): number {
	if (ms >= f.ms) return f.objetivo;
	const remaining = 1 - Math.max(0, ms) / f.ms;
	return f.desde + (f.objetivo - f.desde) * (1 - remaining ** CURVE);
}

/** Qué sector queda bajo la aguja con la rueda girada `angulo` grados. */
export function sectorUnderNeedle(angle: number, n: number): number {
	return Math.floor(modulo(-angle, 360) / (360 / n));
}

/** El trazado SVG de un sector, con centro en (0, 0). */
export function sectorPath(i: number, n: number, r: number): string {
	const point = (degrees: number) => {
		const a = (degrees * Math.PI) / 180;
		return `${(r * Math.sin(a)).toFixed(3)} ${(-r * Math.cos(a)).toFixed(3)}`;
	};
	const start = (i * 360) / n;
	const to = ((i + 1) * 360) / n;
	return `M0 0 L${point(start)} A${r} ${r} 0 0 1 ${point(to)} Z`;
}

/**
 * El nombre, cortado para que quepa en `maxEm` (el ancho de un radio de la
 * ruleta). Una letra latina o cirílica ocupa cerca de media `em`; una de japonés,
 * coreano o chino, una entera. Se cuenta por caracteres, no por unidades de
 * UTF-16, para no partir un emoji.
 */
export function truncateName(name: string, maxEm: number): string {
	const letters = Array.from(name);
	let used = 0;
	for (const [i, c] of letters.entries()) {
		used += (c.codePointAt(0) ?? 0) >= 0x2e80 ? 1 : 0.56;
		if (used > maxEm) return `${letters.slice(0, Math.max(1, i - 1)).join("")}…`;
	}
	return name;
}

/**
 * ¿Es una partida de varios recién abierta, sin que nadie haya decidido su mano?
 * Lo que no lo sea (retomar una a medias, volver a una en marcha) ya tiene
 * decidido quién empezó, y no hay nada que sortear.
 */
export function isGameNotStarted(v: Pick<TableView, "jugadores" | "general">): boolean {
	return (
		v.jugadores.length >= 2 &&
		v.general.turno.numero === 0 &&
		(v.general.mulligan?.decididos.length ?? 0) === 0
	);
}
