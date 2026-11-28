import type { CardId } from "@/bindings/CardId";
import type { CardView } from "@/bindings/CardView";
import type { PlayerId } from "@/bindings/PlayerId";
import type { PlayerView } from "@/bindings/PlayerView";

/**
 * The little that the screen decides about the commander damage table: which
 * columns it has and what is asked of the engine. How much each thing is worth
 * is counted by `crates/mesa` (`CommanderDamage` lowers life; `CastCount`, the
 * tax).
 */

export type CommanderInfo = { id: CardId; nombre: string; dueno: PlayerId };

/** The commanders visible on the table, by owner and then by card. */
export function commandersOf(
	cards: Record<number, Pick<CardView, "id" | "dueno" | "origen">>,
): CommanderInfo[] {
	const out: CommanderInfo[] = [];
	for (const c of Object.values(cards)) {
		if (c.origen?.info.esComandante)
			out.push({ id: c.id, nombre: c.origen.nombre, dueno: c.dueno });
	}
	return out.sort((a, b) => a.dueno - b.dueno || a.id - b.id);
}

/**
 * What is sent to the engine when adding `delta` to a damage of `current`: never
 * more than there is to remove (the engine would give back extra life).
 */
export function safeDelta(current: number, delta: number): number {
	return Math.max(delta, -current) || 0;
}

/** The highest damage received from a single commander. */
export function maxDamage(j: Pick<PlayerView, "danoComandante">): number {
	return Math.max(0, ...Object.values(j.danoComandante));
}

/** Has it received lethal damage from one same commander? */
export function isLethal(j: Pick<PlayerView, "danoComandante">, limit: number): boolean {
	return maxDamage(j) >= limit;
}

/** The tax for casting a commander again: 2 per time, unless it does not carry it. */
export function taxOf(
	owner: Pick<PlayerView, "lanzamientos" | "sinCosteExtra"> | undefined,
	commander: CardId,
): number {
	if (!owner || owner.sinCosteExtra.includes(commander)) return 0;
	return (owner.lanzamientos[commander] ?? 0) * 2;
}
