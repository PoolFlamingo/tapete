import { create } from "zustand";
import type { AbsentPlayer } from "@/bindings/AbsentPlayer";
import type { NetRole } from "@/bindings/NetRole";
import type { PlayerId } from "@/bindings/PlayerId";
import type { PlayerLink } from "@/bindings/PlayerLink";
import type { RoomMember } from "@/bindings/RoomMember";

/** How the connection to the online game is doing (for the table notice). */
export type ConnectionState = "conectada" | "reconectando" | "buscando" | "perdida";

/** How the direct-code host's majority is doing (Phase K). */
export type NetMajority = { activa: boolean; conectados: number; total: number };

/** A player missing from the game: for `haceMs` when it was learnt, at `visto` (local clock). */
export type SeenAbsentee = AbsentPlayer & { visto: number };

/**
 * **The online game** on screen: this app's role, the code to invite (the host), who is in the
 * room and how the connection is doing. It is filled by
 * `features/table/net/net-connection.ts` with what Rust says (`net_state` and the `red://aviso`
 * notices).
 */
type NetStore = {
	papel: NetRole | null;
	codigo: string | null;
	sala: RoomMember[];
	empezada: boolean;
	conexion: ConnectionState;
	/** The reconnection attempt in progress (1–5). */
	intento: number;
	/**
	 * What must be added to the local time (`Date.now()`) to get the host's (E10): the turn timer
	 * counts from theirs.
	 */
	desfaseMs: number;
	/** How each player's link with the host is doing (RTT and path). */
	enlaces: PlayerLink[];
	/** The players not connected to the host (G8). */
	ausentes: SeenAbsentee[];
	/** Who is being tried while looking for another host (Phase K). */
	candidato: PlayerId | null;
	/** If this app is the host: how many are connected and whether play is possible. */
	mayoria: NetMajority | null;
	/**
	 * Until when (`Date.now()`) the app counts as «coming back» after returning from the
	 * background: a connection that dropped while asleep is shown as «reconnecting», not as an
	 * error (0: not coming back).
	 */
	volviendoHasta: number;
	poner: (changes: Partial<Omit<NetStore, "poner" | "olvidar">>) => void;
	olvidar: () => void;
};

const EMPTY = {
	papel: null,
	codigo: null,
	sala: [],
	empezada: false,
	conexion: "conectada" as const,
	intento: 0,
	desfaseMs: 0,
	enlaces: [] as PlayerLink[],
	ausentes: [] as SeenAbsentee[],
	candidato: null as PlayerId | null,
	mayoria: null as NetMajority | null,
	volviendoHasta: 0,
};

export const useNet = create<NetStore>((set) => ({
	...EMPTY,
	poner: (changes) => set(changes),
	olvidar: () => set(EMPTY),
}));
