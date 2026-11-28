import type { Change } from "@/bindings/Change";
import type { Event } from "@/bindings/Event";

/**
 * Lo poco de Planechase y Archenemy que decide la pantalla. El dado, el
 * Planeswalk y los planes los resuelve `crates/mesa`.
 */

/**
 * ¿Salió Planeswalk en el dado y aún no se ha hecho? Se mira hacia atrás en
 * el registro: lo primero que aparece, un Planeswalk (ya hecho) o una tirada.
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

/** ¿Es este jugador el archienemigo de la partida? */
export function isArchenemy(archenemy: number | null | undefined, player: number | null): boolean {
	return archenemy != null && player === archenemy;
}
