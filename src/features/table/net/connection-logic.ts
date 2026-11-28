import type { ConnectionState } from "@/stores/net-store";

/**
 * How the online game's connection is shown. A connection "lost" right after
 * coming back from the background (`rejoiningUntil`) is not yet an error: the app
 * is reconnecting, so it is shown as "coming back".
 */
export type ConnectionLook = ConnectionState | "rejoining";

export function connectionLook(
	connection: ConnectionState,
	rejoiningUntil: number,
	now: number,
): ConnectionLook {
	return connection === "lost" && now < rejoiningUntil ? "rejoining" : connection;
}
