import type { CardId } from "@/bindings/CardId";
import type { CardView } from "@/bindings/CardView";
import type { PlayerId } from "@/bindings/PlayerId";
import type { PlayerView } from "@/bindings/PlayerView";

/**
 * The little that the screen decides about the commander damage table: which
 * columns it has and what is asked of the engine. How much each thing is worth
 * is counted by `crates/table_engine` (`CommanderDamage` lowers life; `CastCount`, the
 * tax).
 */

export type CommanderInfo = { id: CardId; name: string; owner: PlayerId };

/** The commanders visible on the table, by owner and then by card. */
export function commandersOf(
	cards: Record<number, Pick<CardView, "id" | "owner" | "origin">>,
): CommanderInfo[] {
	const out: CommanderInfo[] = [];
	for (const c of Object.values(cards)) {
		if (c.origin?.info.isCommander) out.push({ id: c.id, name: c.origin.name, owner: c.owner });
	}
	return out.sort((a, b) => a.owner - b.owner || a.id - b.id);
}

/**
 * What is sent to the engine when adding `delta` to a damage of `current`: never
 * more than there is to remove (the engine would give back extra life).
 */
export function safeDelta(current: number, delta: number): number {
	return Math.max(delta, -current) || 0;
}

/** The highest damage received from a single commander. */
export function maxDamage(j: Pick<PlayerView, "commanderDamage">): number {
	return Math.max(0, ...Object.values(j.commanderDamage));
}

/** Has it received lethal damage from one same commander? */
export function isLethal(j: Pick<PlayerView, "commanderDamage">, limit: number): boolean {
	return maxDamage(j) >= limit;
}

/**
 * The tax for casting a commander again: 2 per time, unless it does not carry it. With the
 * shared tax the engine keeps the same count (the times any was lost) for all the commanders.
 */
export function taxOf(
	owner: Pick<PlayerView, "castCount" | "noExtraCost"> | undefined,
	commander: CardId,
): number {
	if (!owner || owner.noExtraCost.includes(commander)) return 0;
	return (owner.castCount[commander] ?? 0) * 2;
}
