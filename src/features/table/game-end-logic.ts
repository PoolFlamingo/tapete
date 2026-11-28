import type { PlayerId } from "@/bindings/PlayerId";
import type { TeamId } from "@/bindings/TeamId";

/**
 * **Cuentas del final de partida** (H1). Quién queda en pie, el orden de
 * los puestos y la duración los calcula Rust (`mesa::resumir`); aquí solo lo
 * que decide qué proponer en la pantalla.
 */

/** Lo mínimo de cada jugador que hace falta para saber si queda un ganador. */
export type PlayerStatus = { eliminado: boolean; equipo: TeamId | null };

/**
 * Los que ganarían si se terminara ahora: el único que sigue en pie o, con
 * equipos, todos los del único equipo que sigue en pie. Vacío si hay más de
 * uno (o de un equipo) en pie, si no queda nadie o si se juega solo.
 */
export function standingWinners(
	seats: readonly PlayerId[],
	state: (id: PlayerId) => PlayerStatus | undefined,
): PlayerId[] {
	if (seats.length < 2) return [];
	const living = seats.filter((id) => state(id)?.eliminado === false);
	if (living.length === 0) return [];
	if (living.length === 1) return living;
	const first = state(living[0] ?? 0)?.equipo ?? null;
	if (first === null) return [];
	return living.every((id) => state(id)?.equipo === first) ? living : [];
}

/** `1:05` o `1:02:03`: el tiempo de una partida. */
export function formatDuration(ms: number): string {
	const total = Math.max(0, Math.floor(ms / 1000));
	const h = Math.floor(total / 3600);
	const m = Math.floor((total % 3600) / 60);
	const s = total % 60;
	const pad2 = (n: number) => String(n).padStart(2, "0");
	return h > 0 ? `${h}:${pad2(m)}:${pad2(s)}` : `${m}:${pad2(s)}`;
}
