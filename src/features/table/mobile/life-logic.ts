import type { Action } from "@/bindings/Action";
import type { CardId } from "@/bindings/CardId";
import type { PlayerId } from "@/bindings/PlayerId";
import { safeDelta } from "../commander-damage";

/**
 * **Las cuentas de la pantalla de vida del móvil.** Cada objetivo (un jugador
 * o el fantasma del solitario) y cada cosa que se le cuenta (vida, veneno,
 * daño de un comandante) acaba en la misma `Accion` que mandan hoy los
 * marcadores del tablero; aquí solo se juntan los toques (un solo evento por
 * rachas, como `VidaJugador`) y se reparte lo mismo a varios objetivos.
 */

export type LifeTarget =
	| { tipo: "jugador"; id: PlayerId }
	| { tipo: "fantasma" }
	/** Uno de los otros fantasmas, por su sitio en `fantasmasExtra`. */
	| { tipo: "otroFantasma"; i: number };

/**
 * El nombre de un fantasma: «Fantasma» si es el único y, si hay varios, con su
 * número. `otro`: su sitio en `fantasmasExtra` (`null`, el primero).
 */
export function ghostName(
	t: (source: string, vars?: Record<string, string | number>) => string,
	other: number | null,
	others: number,
): string {
	if (others === 0) return t("Fantasma");
	return t("Fantasma {i}", { i: other === null ? 1 : other + 2 });
}

/** Qué se está contando. */
export type StatKind =
	| { que: "vida" }
	| { que: "veneno" }
	| { que: "comandante"; comandante: CardId };

export const sameTarget = (a: LifeTarget, b: LifeTarget): boolean => targetKey(a) === targetKey(b);

function targetKey(o: LifeTarget): string {
	return o.tipo === "fantasma" ? "f" : o.tipo === "otroFantasma" ? `f${o.i}` : `j${o.id}`;
}

/** La clave de un objetivo con una cuenta (donde se juntan los toques). */
export function keyFor(o: LifeTarget, c: StatKind): string {
	const who = targetKey(o);
	return c.que === "comandante" ? `${who}:c${c.comandante}` : `${who}:${c.que}`;
}

/**
 * La `Accion` de sumar `delta` a `cuenta` de `o`. `actual`: lo que ya tiene (el
 * daño de comandante nunca baja de 0: se manda lo que quita de verdad).
 * `null` si no hay nada que mandar.
 */
export function actionFor(o: LifeTarget, c: StatKind, delta: number, current = 0): Action | null {
	if (delta === 0) return null;
	if (c.que === "vida") {
		if (o.tipo === "otroFantasma") return { que: "vidaOtroFantasma", fantasma: o.i, delta };
		return o.tipo === "fantasma"
			? { que: "vidaFantasma", delta }
			: { que: "vida", jugador: o.id, delta };
	}
	if (c.que === "veneno") {
		if (o.tipo === "otroFantasma") return { que: "venenoOtroFantasma", fantasma: o.i, delta };
		return o.tipo === "fantasma"
			? { que: "venenoFantasma", delta }
			: { que: "veneno", jugador: o.id, delta };
	}
	const d = safeDelta(current, delta);
	if (d === 0) return null;
	if (o.tipo === "otroFantasma")
		return {
			que: "danoComandanteOtroFantasma",
			fantasma: o.i,
			comandante: c.comandante,
			delta: d,
		};
	return o.tipo === "fantasma"
		? { que: "danoComandanteFantasma", comandante: c.comandante, delta: d }
		: { que: "danoComandante", jugador: o.id, comandante: c.comandante, delta: d };
}

/** Cuánto suma un toque y cuánto una pulsación larga. */
export const TAP_STEP = 1;
export const LONG_STEP = 10;
/** Lo que hay que mantener el botón para que sume de 10 en 10, y cada cuánto repite, en ms. */
export const HOLD_MS = 500;
export const REPEAT_MS = 350;

export interface HoldRepeater {
	/** El dedo baja: si se mantiene, `alMantener` salta pronto y luego se repite. */
	bajar(): void;
	/** El dedo sube. Devuelve `true` si fue un toque (no se mantuvo lo bastante). */
	subir(): boolean;
	cancelar(): void;
}

/** Mantener pulsado un botón de ±: un toque suma 1 y mantenido suma 10, repetido. */
export function createHoldRepeater(
	onHold: () => void,
	ms = HOLD_MS,
	every = REPEAT_MS,
): HoldRepeater {
	let wait: ReturnType<typeof setTimeout> | null = null;
	let repeater: ReturnType<typeof setInterval> | null = null;
	let wasHeld = false;
	const stop = () => {
		if (wait !== null) clearTimeout(wait);
		if (repeater !== null) clearInterval(repeater);
		wait = null;
		repeater = null;
	};
	return {
		bajar() {
			stop();
			wasHeld = false;
			wait = setTimeout(() => {
				wait = null;
				wasHeld = true;
				onHold();
				repeater = setInterval(onHold, every);
			}, ms);
		},
		subir() {
			const wasTap = !wasHeld && wait !== null;
			stop();
			wasHeld = false;
			return wasTap;
		},
		cancelar() {
			stop();
			wasHeld = false;
		},
	};
}

/**
 * Junta los toques de cada clave y manda la suma cuando dejan de llegar
 * durante `ms` (un solo evento en el registro por racha, como el marcador del
 * tablero). `pendiente` dice lo que va sin mandar, para enseñarlo.
 */
export interface Accumulator {
	sumar(key: string, delta: number): void;
	pendiente(key: string): number;
	/** Manda ya lo que haya (al cerrar la pantalla). */
	vaciar(): void;
}

export function createAccumulator(
	send: (key: string, delta: number) => void,
	notify: () => void,
	ms = 700,
): Accumulator {
	const sums = new Map<string, number>();
	const timers = new Map<string, ReturnType<typeof setTimeout>>();
	const flush = (key: string) => {
		const n = sums.get(key) ?? 0;
		sums.delete(key);
		const r = timers.get(key);
		if (r !== undefined) clearTimeout(r);
		timers.delete(key);
		if (n !== 0) send(key, n);
		notify();
	};
	return {
		sumar(key, delta) {
			sums.set(key, (sums.get(key) ?? 0) + delta);
			const r = timers.get(key);
			if (r !== undefined) clearTimeout(r);
			timers.set(
				key,
				setTimeout(() => flush(key), ms),
			);
			notify();
		},
		pendiente: (key) => sums.get(key) ?? 0,
		vaciar() {
			for (const key of [...sums.keys()]) flush(key);
		},
	};
}

/** Los objetivos que quedan tras tocar uno: se suma o se quita, y siempre queda al menos uno. */
export function toggleTarget(selected: LifeTarget[], o: LifeTarget): LifeTarget[] {
	const isIncluded = selected.some((x) => sameTarget(x, o));
	if (!isIncluded) return [...selected, o];
	return selected.length > 1 ? selected.filter((x) => !sameTarget(x, o)) : selected;
}

/** Lo justo de un jugador y de los equipos para la vida compartida (2HG). */
type PlayerWithLife = { id: PlayerId; vida: number; equipo: number | null };
type TeamWithLife = { id: number; vidaCompartida?: number | null };

/** El equipo de `j` si comparte la vida (`null` si no). */
function sharedTeam(
	j: PlayerWithLife,
	teams: readonly TeamWithLife[] | undefined,
): TeamWithLife | null {
	if (j.equipo === null) return null;
	const e = teams?.find((x) => x.id === j.equipo);
	return e && e.vidaCompartida != null ? e : null;
}

/** La vida que cuenta de un jugador: la del equipo si la comparten. */
export function lifeOf(j: PlayerWithLife, teams: readonly TeamWithLife[] | undefined): number {
	return sharedTeam(j, teams)?.vidaCompartida ?? j.vida;
}

/**
 * Quién recibe de verdad un cambio de `c` sobre `o`. Con vida compartida, el
 * equipo es **un solo objetivo** (el compañero de asiento más bajo): elegir a
 * los dos no la cambia dos veces y los dos enseñan lo mismo sin mandar. Lo
 * demás (veneno, daño de comandante) es de cada jugador.
 */
export function countedTarget(
	o: LifeTarget,
	c: StatKind,
	players: Readonly<Record<number, PlayerWithLife>>,
	teams: readonly TeamWithLife[] | undefined,
): LifeTarget {
	if (o.tipo !== "jugador" || c.que !== "vida") return o;
	const j = players[o.id];
	if (!j || !sharedTeam(j, teams)) return o;
	const ids = Object.values(players)
		.filter((x) => x.equipo === j.equipo)
		.map((x) => x.id);
	return { tipo: "jugador", id: Math.min(...ids) };
}

/** Los objetivos elegidos sin repetir ninguno de verdad (`objetivoQueCuenta`). */
export function countedTargets(
	selected: readonly LifeTarget[],
	c: StatKind,
	players: Readonly<Record<number, PlayerWithLife>>,
	teams: readonly TeamWithLife[] | undefined,
): LifeTarget[] {
	const seen = new Set<string>();
	const out: LifeTarget[] = [];
	for (const o of selected) {
		const r = countedTarget(o, c, players, teams);
		const key = keyFor(r, c);
		if (seen.has(key)) continue;
		seen.add(key);
		out.push(r);
	}
	return out;
}
