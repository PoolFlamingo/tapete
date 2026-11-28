import type { PlayerId } from "@/bindings/PlayerId";
import type { PlayerView } from "@/bindings/PlayerView";
import type { Variants } from "@/bindings/Variants";

/**
 * Lo poco de equipos que decide la pantalla: avisar de un ataque a un
 * compañero. Quién es oponente de quién lo decide `crates/mesa`.
 */

/** ¿Tienen el mismo equipo? Sin equipo, nunca. */
export function areTeammates(
	players: Record<number, Pick<PlayerView, "equipo"> | undefined>,
	a: PlayerId,
	b: PlayerId,
): boolean {
	if (a === b) return false;
	const teamOfA = players[a]?.equipo ?? null;
	return teamOfA !== null && teamOfA === (players[b]?.equipo ?? null);
}

/** Si la partida deja atacarse entre compañeros (sin equipos, todos son rivales). */
export function hasFriendlyFire(variants: Variants | null): boolean {
	const e = variants?.equipos;
	if (!e || e.tipo === "ninguno") return true;
	return e.tipo === "equipos" && e.fuegoAmigo;
}

/** ¿Atacar de `a` a `b` merece un aviso? Es un compañero y el fuego amigo está apagado. */
export function attacksTeammate(
	players: Record<number, Pick<PlayerView, "equipo"> | undefined>,
	variants: Variants | null,
	a: PlayerId,
	b: PlayerId,
): boolean {
	return !hasFriendlyFire(variants) && areTeammates(players, a, b);
}
