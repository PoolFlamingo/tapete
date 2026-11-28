import type { PlayerId } from "@/bindings/PlayerId";
import type { PlayerView } from "@/bindings/PlayerView";
import type { Variants } from "@/bindings/Variants";

/**
 * The little about teams that the screen decides: warning of an attack on a
 * teammate. Who is whose opponent is decided by `crates/table_engine`.
 */

/** Do they have the same team? Without a team, never. */
export function areTeammates(
	players: Record<number, Pick<PlayerView, "team"> | undefined>,
	a: PlayerId,
	b: PlayerId,
): boolean {
	if (a === b) return false;
	const teamOfA = players[a]?.team ?? null;
	return teamOfA !== null && teamOfA === (players[b]?.team ?? null);
}

/** Whether the game lets teammates attack each other (without teams, all are opponents). */
export function hasFriendlyFire(variants: Variants | null): boolean {
	const e = variants?.teams;
	if (!e || e.type === "none") return true;
	return e.type === "teams" && e.friendlyFire;
}

/** Does attacking from `a` to `b` deserve a warning? It is a teammate and friendly fire is off. */
export function attacksTeammate(
	players: Record<number, Pick<PlayerView, "team"> | undefined>,
	variants: Variants | null,
	a: PlayerId,
	b: PlayerId,
): boolean {
	return !hasFriendlyFire(variants) && areTeammates(players, a, b);
}
