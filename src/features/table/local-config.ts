import type { Format } from "@/bindings/Format";
import type { MulliganMode } from "@/bindings/MulliganMode";
import type { Options } from "@/bindings/Options";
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
 * by `crates/table_engine`.
 */

export type LocalTeamMode = "none" | "teams" | "twoHeaded" | "archenemy";

export type LocalSeat = {
	name: string;
	deckId: string;
	/** The team (0 to `MAX_TEAMS - 1`), or `null` if on their own. */
	team: number | null;
	/** The deck's game list, if only a part is played. */
	list?: string;
};

export type LocalSettings = {
	format: Format;
	/** Everyone's life at the start, or `null` for that of the format (and of Two-Headed Giant). */
	startingLife: number | null;
	/** The mulligan, or `null` for that of the format. */
	mulligan: MulliganMode | null;
	mode: LocalTeamMode;
	friendlyFire: boolean;
	sharedLife: boolean;
	/** With teams, teammates see each other's hand without asking (by default yes). */
	teammateHand: boolean;
	/** The archenemy's seat (with `modo: "archenemy"`). */
	archenemy: number;
	/** Planechase: a shared deck of planes with the planar die. */
	planechase: boolean;
	/** The step indicator (phases): chosen here and fixed for the whole game. */
	steps: boolean;
	/** The combat assistance (`Variants.combat`): chosen here and fixed for the whole game. */
	combat: boolean;
	/** A player's commanders share their tax (`Variants.sharedTax`); only in Commander. */
	sharedTax: boolean;
	/** Unidentified cards are played (`TableConfig.unidentified`). */
	unidentified: boolean;
	/** Each player draws by themselves at the start of their turn (`Assists.drawAtStart`); off, a «Draw» button. */
	drawAtStart: boolean;
	/** Games in the match: 1 (a single one), 3 or 5. */
	bestOf: BestOf;
	/**
	 * Whether a player may change deck or list between games; the others are told. There is
	 * no sideboard (Pablo, 2026-12-09): what is played is the list.
	 */
	deckChange: boolean;
	/** The seat that starts, or `null` to draw it. */
	first: number | null;
};

/** The lengths of a match (`table_engine::matches::DURATIONS`). */
export type BestOf = 1 | 3 | 5;

/** The formats played in matches (best of 3 or 5). */
export function playsMatches(f: Format): boolean {
	return f === "constructed" || f === "limited";
}

export const DEFAULT_LOCAL_SETTINGS: LocalSettings = {
	format: "commander",
	startingLife: null,
	mulligan: null,
	mode: "none",
	friendlyFire: false,
	sharedLife: false,
	teammateHand: true,
	archenemy: 0,
	planechase: false,
	steps: false,
	combat: false,
	sharedTax: false,
	unidentified: false,
	drawAtStart: true,
	bestOf: 1,
	deckChange: false,
	first: null,
};

/** The players that fit at a table. */
export const MAX_PLAYERS = 10;
/** The teams that can be made (with 10 players, pairs). */
export const MAX_TEAMS = TEAM_COLORS.length;

/** What prevents starting with these teams, if anything. */
export type TeamsProblem = "noTeammates" | "twoHeadedPairs";

export function teamsProblem(
	seats: Pick<LocalSeat, "team">[],
	mode: LocalTeamMode,
): TeamsProblem | null {
	if (mode === "twoHeaded") {
		return seats.length >= 4 && seats.length % 2 === 0 ? null : "twoHeadedPairs";
	}
	if (mode === "teams") {
		const tally = new Map<number, number>();
		for (const a of seats) {
			if (a.team !== null) tally.set(a.team, (tally.get(a.team) ?? 0) + 1);
		}
		return [...tally.values()].some((n) => n >= 2) ? null : "noTeammates";
	}
	return null;
}

/** The archenemy's seat, within the existing ones. */
export function archenemySeat(a: LocalSettings, players: number): number {
	return Math.max(0, Math.min(a.archenemy, players - 1));
}

export function variantsFrom(a: LocalSettings, players = MAX_PLAYERS): Variants {
	return {
		// Archenemy is "all against one": the others go in a team without friendly fire.
		teams:
			a.mode === "teams" || a.mode === "archenemy"
				? { type: "teams", friendlyFire: a.mode === "teams" && a.friendlyFire }
				: a.mode === "twoHeaded"
					? { type: "twoHeadedGiant" }
					: { type: "none" },
		archenemy: a.mode === "archenemy" ? archenemySeat(a, players) : null,
		planechase: a.planechase,
		privateHandsInTeam: !a.teammateHand,
		steps: a.steps,
		combat: a.combat,
		sharedTax: a.format === "commander" && a.sharedTax,
	};
}

/** A team's name; the screen supplies it translated (`Team {n}`). */
export type TeamNamer = (n: number) => string;

/**
 * The existing teams: those that have someone, with their color and, if asked,
 * shared life. In "Two-Headed Giant" the engine sets them up (pairs by seat).
 */
export function teamsOf(
	seats: Pick<LocalSeat, "team">[],
	a: LocalSettings,
	startingLife: number,
	name: TeamNamer,
	heroes = name(1),
): Team[] {
	if (a.mode === "archenemy") {
		return [{ id: 0, name: heroes, color: AGAINST_ARCHENEMY_COLOR, sharedLife: null }];
	}
	if (a.mode !== "teams") return [];
	const used = [...new Set(seats.map((x) => x.team).filter((e): e is number => e !== null))];
	return used
		.sort((x, y) => x - y)
		.map((id) => ({
			id,
			name: name(id + 1),
			color: TEAM_COLORS[id % TEAM_COLORS.length],
			sharedLife: a.sharedLife ? startingLife : null,
		}));
}

/** The options of the game: those of the format, with what has been changed. */
export function localOptions(a: LocalSettings, players: number): Options {
	const factory = factoryOptions(a.format, players, variantsFrom(a, players).teams);
	return {
		...factory,
		startingLife: a.startingLife ?? factory.startingLife,
		mulligan: a.mulligan ?? factory.mulligan,
		assists: { ...factory.assists, drawAtStart: a.drawAtStart },
	};
}

/** The local game's `TableConfig`. */
export function buildConfig(
	seats: LocalSeat[],
	a: LocalSettings,
	name: TeamNamer,
	heroes?: string,
): TableConfig {
	const variants = variantsFrom(a, seats.length);
	const options = localOptions(a, seats.length);
	const byTeams = a.mode === "teams";
	const archenemySide = variants.archenemy;
	const players: TablePlayer[] = seats.map((s, i) => ({
		deckId: s.deckId,
		name: s.name.trim(),
		color: PLAYER_COLORS[i % PLAYER_COLORS.length],
		list: s.list,
		team:
			archenemySide !== null
				? i === archenemySide
					? undefined
					: 0
				: byTeams && s.team !== null
					? s.team
					: undefined,
	}));
	return {
		players: players,
		format: a.format,
		variants: variants,
		options: options,
		intensity: "off",
		teams: teamsOf(seats, a, options.startingLife, name, heroes),
		first: a.first !== null && a.first < seats.length ? a.first : undefined,
		// A match needs an opponent and a format played in matches.
		bestOf: a.bestOf > 1 && seats.length >= 2 && playsMatches(a.format) ? a.bestOf : undefined,
		deckChange: a.deckChange || undefined,
		unidentified: a.unidentified || undefined,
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
		first: a.first === null ? null : next(a.first),
		archenemy: next(a.archenemy),
	};
}

/** The settings after removing seat `i`. */
export function settingsAfterRemove(a: LocalSettings, i: number): LocalSettings {
	const shiftDown = (v: number) => (v > i ? v - 1 : v);
	return {
		...a,
		first: a.first === null || a.first === i ? null : shiftDown(a.first),
		archenemy: a.archenemy === i ? 0 : shiftDown(a.archenemy),
	};
}
