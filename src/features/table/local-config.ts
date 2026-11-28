import type { Format } from "@/bindings/Format";
import type { TableConfig } from "@/bindings/TableConfig";
import type { TablePlayer } from "@/bindings/TablePlayer";
import type { Team } from "@/bindings/Team";
import type { Variants } from "@/bindings/Variants";
import { AGAINST_ARCHENEMY_COLOR, PLAYER_COLORS, TEAM_COLORS } from "./colors";
import { factoryOptions } from "./factory-options";

/**
 * **La configuración de una partida local** a partir de lo que se rellena en
 * el diálogo: los asientos, el formato y cómo se juega por equipos. Es solo
 * armar el `ConfigMesa`; las reglas (quién es oponente de quién, la vida del
 * equipo) las aplica `crates/mesa`.
 */

export type LocalTeamMode = "ninguno" | "equipos" | "dosCabezas" | "archienemigo";

export type LocalSeat = {
	nombre: string;
	deckId: string;
	/** El equipo (0 a `MAX_EQUIPOS - 1`), o `null` si va por su cuenta. */
	equipo: number | null;
	/** La lista para jugar del deck, si se juega solo una parte. */
	lista?: string;
};

export type LocalSettings = {
	formato: Format;
	modo: LocalTeamMode;
	fuegoAmigo: boolean;
	vidaCompartida: boolean;
	/** Con equipos, los compañeros se ven la mano sin pedirla (de fábrica sí). */
	manoDelCompanero: boolean;
	/** El asiento del archienemigo (con `modo: "archienemigo"`). */
	archienemigo: number;
	/** Planechase: un mazo común de planos con el dado planar. */
	planechase: boolean;
	/** Partidas del encuentro: 1 (una suelta), 3 o 5. */
	alMejorDe: BestOf;
	/** El asiento que empieza, o `null` para sortearlo. */
	primero: number | null;
};

/** Las duraciones de un encuentro (`mesa::encuentro::DURACIONES`). */
export type BestOf = 1 | 3 | 5;

/** Los formatos con banquillo entre partidas. */
export function hasSideboard(f: Format): boolean {
	return f === "constructed" || f === "limited";
}

export const DEFAULT_LOCAL_SETTINGS: LocalSettings = {
	formato: "commander",
	modo: "ninguno",
	fuegoAmigo: false,
	vidaCompartida: false,
	manoDelCompanero: true,
	archienemigo: 0,
	planechase: false,
	alMejorDe: 1,
	primero: null,
};

/** Los jugadores que caben en una mesa. */
export const MAX_PLAYERS = 10;
/** Los equipos que se pueden hacer (con 10 jugadores, parejas). */
export const MAX_TEAMS = TEAM_COLORS.length;

/** Lo que impide empezar con estos equipos, si algo. */
export type TeamsProblem = "sinCompaneros" | "dosCabezasPares";

export function teamsProblem(
	seats: Pick<LocalSeat, "equipo">[],
	mode: LocalTeamMode,
): TeamsProblem | null {
	if (mode === "dosCabezas") {
		return seats.length >= 4 && seats.length % 2 === 0 ? null : "dosCabezasPares";
	}
	if (mode === "equipos") {
		const tally = new Map<number, number>();
		for (const a of seats) {
			if (a.equipo !== null) tally.set(a.equipo, (tally.get(a.equipo) ?? 0) + 1);
		}
		return [...tally.values()].some((n) => n >= 2) ? null : "sinCompaneros";
	}
	return null;
}

/** El asiento del archienemigo, dentro de los que hay. */
export function archenemySeat(a: LocalSettings, players: number): number {
	return Math.max(0, Math.min(a.archienemigo, players - 1));
}

export function variantsFrom(a: LocalSettings, players = MAX_PLAYERS): Variants {
	return {
		// Archenemy es «todos contra uno»: los demás van en un equipo sin fuego amigo.
		equipos:
			a.modo === "equipos" || a.modo === "archienemigo"
				? { tipo: "equipos", fuegoAmigo: a.modo === "equipos" && a.fuegoAmigo }
				: a.modo === "dosCabezas"
					? { tipo: "dosCabezas" }
					: { tipo: "ninguno" },
		archenemy: a.modo === "archienemigo" ? archenemySeat(a, players) : null,
		planechase: a.planechase,
		manoPrivadaEnEquipo: !a.manoDelCompanero,
	};
}

/** El nombre de un equipo; lo pone la pantalla traducido (`Equipo {n}`). */
export type TeamNamer = (n: number) => string;

/**
 * Los equipos que hay: los que tienen a alguien, con su color y, si se pide,
 * la vida compartida. En «Dos Cabezas» los monta el motor (parejas por asiento).
 */
export function teamsOf(
	seats: Pick<LocalSeat, "equipo">[],
	a: LocalSettings,
	startingLife: number,
	name: TeamNamer,
	heroes = name(1),
): Team[] {
	if (a.modo === "archienemigo") {
		return [{ id: 0, nombre: heroes, color: AGAINST_ARCHENEMY_COLOR, vidaCompartida: null }];
	}
	if (a.modo !== "equipos") return [];
	const used = [...new Set(seats.map((x) => x.equipo).filter((e): e is number => e !== null))];
	return used
		.sort((x, y) => x - y)
		.map((id) => ({
			id,
			nombre: name(id + 1),
			color: TEAM_COLORS[id % TEAM_COLORS.length],
			vidaCompartida: a.vidaCompartida ? startingLife : null,
		}));
}

/** El `ConfigMesa` de la partida local. */
export function buildConfig(
	seats: LocalSeat[],
	a: LocalSettings,
	name: TeamNamer,
	heroes?: string,
): TableConfig {
	const variants = variantsFrom(a, seats.length);
	const options = factoryOptions(a.formato, seats.length, variants.equipos);
	const byTeams = a.modo === "equipos";
	const archenemySide = variants.archenemy;
	const players: TablePlayer[] = seats.map((s, i) => ({
		deckId: s.deckId,
		nombre: s.nombre.trim(),
		color: PLAYER_COLORS[i % PLAYER_COLORS.length],
		lista: s.lista,
		equipo:
			archenemySide !== null
				? i === archenemySide
					? undefined
					: 0
				: byTeams && s.equipo !== null
					? s.equipo
					: undefined,
	}));
	return {
		jugadores: players,
		formato: a.formato,
		variantes: variants,
		opciones: options,
		intensidad: "apagado",
		equipos: teamsOf(seats, a, options.vidaInicial, name, heroes),
		primero: a.primero !== null && a.primero < seats.length ? a.primero : undefined,
		// Un encuentro necesita rival y un formato con banquillo.
		alMejorDe:
			a.alMejorDe > 1 && seats.length >= 2 && hasSideboard(a.formato) ? a.alMejorDe : undefined,
	};
}

/**
 * **El orden de los asientos.** Se juega por asientos, de uno al siguiente,
 * así que quién se sienta junto a quién importa (y en Dos Cabezas las parejas
 * son los asientos contiguos). Un orden es una lista `orden[nuevo] = viejo`.
 */

/** El orden que resulta de llevar el asiento `de` a la posición `a`. */
export function orderAfterMove(n: number, from: number, a: number): number[] {
	const order = Array.from({ length: n }, (_, i) => i);
	if (from < 0 || from >= n) return order;
	const [x] = order.splice(from, 1);
	order.splice(Math.max(0, Math.min(a, n - 1)), 0, x);
	return order;
}

/**
 * El orden tras subir (`-1`) o bajar (`+1`) el asiento `i` un puesto, para los
 * botones de las filas (con el dedo no siempre se arrastra bien). `null` si no
 * se puede: ya está en el borde o lo llevaría antes de `primero` (en red, el
 * anfitrión se queda en el asiento 0 y `primero` vale 1).
 */
export function orderAfterShift(n: number, i: number, delta: -1 | 1, first = 0): number[] | null {
	const a = i + delta;
	if (i < first || i >= n || a < first || a >= n) return null;
	return orderAfterMove(n, i, a);
}

/** Un orden cualquiera (Fisher–Yates; `azar` da un número de 0 a 1). */
export function randomOrder(n: number, random: () => number = Math.random): number[] {
	const order = Array.from({ length: n }, (_, i) => i);
	for (let i = n - 1; i > 0; i--) {
		const j = Math.min(i, Math.floor(random() * (i + 1)));
		[order[i], order[j]] = [order[j], order[i]];
	}
	return order;
}

export function applyOrder<T>(list: T[], order: number[]): T[] {
	return order.map((oldIndex) => list[oldIndex]);
}

/**
 * Los ajustes tras reordenar: el asiento que empieza y el del archienemigo
 * siguen siendo los mismos jugadores, ahora en otro sitio.
 */
export function settingsAfterReorder(a: LocalSettings, order: number[]): LocalSettings {
	const next = (oldIndex: number) => Math.max(0, order.indexOf(oldIndex));
	return {
		...a,
		primero: a.primero === null ? null : next(a.primero),
		archienemigo: next(a.archienemigo),
	};
}

/** Los ajustes tras quitar el asiento `i`. */
export function settingsAfterRemove(a: LocalSettings, i: number): LocalSettings {
	const shiftDown = (v: number) => (v > i ? v - 1 : v);
	return {
		...a,
		primero: a.primero === null || a.primero === i ? null : shiftDown(a.primero),
		archienemigo: a.archienemigo === i ? 0 : shiftDown(a.archienemigo),
	};
}
