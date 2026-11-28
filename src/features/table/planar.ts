import type { Change } from "@/bindings/Change";
import type { Event } from "@/bindings/Event";

/**
 * The little of Planechase and Archenemy that the screen decides. The die, the
 * Planeswalk and the schemes are resolved by `crates/mesa`.
 */

/**
 * Did the die roll Planeswalk and it has not been done yet? It looks back
 * through the log: whichever appears first, a Planeswalk (already done) or a
 * roll.
 */
export function pendingPlaneswalk(log: Pick<Event, "cambio">[]): boolean {
	for (let i = log.length - 1; i >= 0; i--) {
		const c: Change | undefined = log[i]?.cambio;
		if (!c) continue;
		if (c.tipo === "accion" && c.accion.que === "planeswalk") return false;
		if (c.tipo === "dadoPlanar") return c.cara === "planeswalk";
	}
	return false;
}

/** Is this player the game's archenemy? */
export function isArchenemy(archenemy: number | null | undefined, player: number | null): boolean {
	return archenemy != null && player === archenemy;
}
