import type { ConnectionState } from "@/stores/net-store";

/**
 * How the online game's connection is shown. A connection "lost" right after
 * coming back from the background (`rejoiningUntil`) is not yet an error: the app
 * is reconnecting, so it is shown as "coming back".
 */
export type ConnectionLook = ConnectionState | "volviendo";

export function connectionLook(
	connection: ConnectionState,
	rejoiningUntil: number,
	now: number,
): ConnectionLook {
	return connection === "perdida" && now < rejoiningUntil ? "volviendo" : connection;
}
