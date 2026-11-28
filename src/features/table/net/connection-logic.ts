import type { ConnectionState } from "@/stores/net-store";

/**
 * Cómo se enseña la conexión de la partida en red. Una conexión «perdida» justo
 * después de volver de segundo plano (`volviendoHasta`) todavía no es un error:
 * la app está reconectando, así que se enseña como «volviendo».
 */
export type ConnectionLook = ConnectionState | "volviendo";

export function connectionLook(
	connection: ConnectionState,
	rejoiningUntil: number,
	now: number,
): ConnectionLook {
	return connection === "perdida" && now < rejoiningUntil ? "volviendo" : connection;
}
