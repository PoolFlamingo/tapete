import type { Format } from "@/bindings/Format";
import type { TableConfig } from "@/bindings/TableConfig";
import type { TablePlayer } from "@/bindings/TablePlayer";
import type { Team } from "@/bindings/Team";
import type { Variants } from "@/bindings/Variants";
import { AGAINST_ARCHENEMY_COLOR, PLAYER_COLORS, TEAM_COLORS } from "./colors";
import { factoryOptions } from "./factory-options";

/**
 * **The configuration of a local game** from what is filled in the dialog: the
 * seats, the format and how team play works. It only assembles the
 * `TableConfig`; the rules (who is whose opponent, the team's life) are applied
 * by `crates/mesa`.
 */

export type LocalTeamMode = "ninguno" | "equipos" | "dosCabezas" | "archienemigo";

export type LocalSeat = {
	nombre: string;
	deckId: string;
	/** The team (0 to `MAX_TEAMS - 1`), or `null` if on their own. */
	equipo: number | null;
	/** The deck's game list, if only a part is played. */
	lista?: string;
};

export type LocalSettings = {
	formato: Format;
	modo: LocalTeamMode;
	fuegoAmigo: boolean;
	vidaCompartida: boolean;
	/** With teams, teammates see each other's hand without asking (by default yes). */
	manoDelCompanero: boolean;
	/** The archenemy's seat (with `modo: "archienemigo"`). */
	archienemigo: number;
	/** Planechase: a shared deck of planes with the planar die. */
	planechase: boolean;
	/** Games in the match: 1 (a single one), 3 or 5. */
	alMejorDe: BestOf;
	/** The seat that starts, or `null` to draw it. */
	primero: number | null;
};

/** The lengths of a match (`mesa::matches::DURATIONS`). */
export type BestOf = 1 | 3 | 5;

/** The formats with a sideboard between games. */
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

/** The players that fit at a table. */
export const MAX_PLAYERS = 10;
/** The teams that can be made (with 10 players, pairs). */
export const MAX_TEAMS = TEAM_COLORS.length;

/** What prevents starting with these teams, if anything. */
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

/** The archenemy's seat, within the existing ones. */
export function archenemySeat(a: LocalSettings, players: number): number {
	return Math.max(0, Math.min(a.archienemigo, players - 1));
}

export function variantsFrom(a: LocalSettings, players = MAX_PLAYERS): Variants {
	return {
		// Archenemy is "all against one": the others go in a team without friendly fire.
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

/** A team's name; the screen supplies it translated (`Team {n}`). */
export type TeamNamer = (n: number) => string;

/**
 * The existing teams: those that have someone, with their color and, if asked,
 * shared life. In "Two-Headed Giant" the engine sets them up (pairs by seat).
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

/** The local game's `TableConfig`. */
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
		// A match needs an opponent and a format with a sideboard.
		alMejorDe:
			a.alMejorDe > 1 && seats.length >= 2 && hasSideboard(a.formato) ? a.alMejorDe : undefined,
	};
}

/**
 * **The seat order.** Play goes by seats, from one to the next, so who sits next
 * to whom matters (and in Two-Headed Giant the pairs are adjacent seats). An
 * order is a list `order[new] = old`.
 */

/** The order resulting from taking seat `from` to position `a`. */
export function orderAfterMove(n: number, from: number, a: number): number[] {
	const order = Array.from({ length: n }, (_, i) => i);
	if (from < 0 || from >= n) return order;
	const [x] = order.splice(from, 1);
	order.splice(Math.max(0, Math.min(a, n - 1)), 0, x);
	return order;
}

/**
 * The order after moving seat `i` up (`-1`) or down (`+1`) one place, for the
 * row buttons (dragging with a finger does not always go well). `null` if it
 * cannot: it is already at the edge or it would take it before `first` (over the
 * network, the host stays in seat 0 and `first` is 1).
 */
export function orderAfterShift(n: number, i: number, delta: -1 | 1, first = 0): number[] | null {
	const a = i + delta;
	if (i < first || i >= n || a < first || a >= n) return null;
	return orderAfterMove(n, i, a);
}

/** Any order (Fisher–Yates; `random` gives a number from 0 to 1). */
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
 * The settings after reordering: the starting seat and the archenemy's are still
 * the same players, now in another place.
 */
export function settingsAfterReorder(a: LocalSettings, order: number[]): LocalSettings {
	const next = (oldIndex: number) => Math.max(0, order.indexOf(oldIndex));
	return {
		...a,
		primero: a.primero === null ? null : next(a.primero),
		archienemigo: next(a.archienemigo),
	};
}

/** The settings after removing seat `i`. */
export function settingsAfterRemove(a: LocalSettings, i: number): LocalSettings {
	const shiftDown = (v: number) => (v > i ? v - 1 : v);
	return {
		...a,
		primero: a.primero === null || a.primero === i ? null : shiftDown(a.primero),
		archienemigo: a.archienemigo === i ? 0 : shiftDown(a.archienemigo),
	};
}
