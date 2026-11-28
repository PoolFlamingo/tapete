import type { PlayerId } from "@/bindings/PlayerId";
import type { TeamId } from "@/bindings/TeamId";

/**
 * **End of game logic** (H1). Who is still standing, the order of the places and
 * the duration are computed by Rust (`table_engine::summarize`); here there is only what
 * decides what to propose on screen.
 */

/** The minimum from each player needed to know whether there is a winner left. */
export type PlayerStatus = { eliminated: boolean; team: TeamId | null };

/**
 * Those who would win if it ended now: the only one still standing or, with
 * teams, all of the only team still standing. Empty if more than one (or more
 * than one team) is standing, if nobody is left or if playing alone.
 */
export function standingWinners(
	seats: readonly PlayerId[],
	state: (id: PlayerId) => PlayerStatus | undefined,
): PlayerId[] {
	if (seats.length < 2) return [];
	const living = seats.filter((id) => state(id)?.eliminated === false);
	if (living.length === 0) return [];
	if (living.length === 1) return living;
	const first = state(living[0] ?? 0)?.team ?? null;
	if (first === null) return [];
	return living.every((id) => state(id)?.team === first) ? living : [];
}

/** `1:05` or `1:02:03`: the time of a game. */
export function formatDuration(ms: number): string {
	const total = Math.max(0, Math.floor(ms / 1000));
	const h = Math.floor(total / 3600);
	const m = Math.floor((total % 3600) / 60);
	const s = total % 60;
	const pad2 = (n: number) => String(n).padStart(2, "0");
	return h > 0 ? `${h}:${pad2(m)}:${pad2(s)}` : `${m}:${pad2(s)}`;
}
