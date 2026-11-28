import { create } from "zustand";
import type { AbsentPlayer } from "@/bindings/AbsentPlayer";
import type { NetRole } from "@/bindings/NetRole";
import type { PlayerId } from "@/bindings/PlayerId";
import type { PlayerLink } from "@/bindings/PlayerLink";
import type { RoomMember } from "@/bindings/RoomMember";

/** How the connection to the online game is doing (for the table notice). */
export type ConnectionState = "conectada" | "reconectando" | "buscando" | "perdida";

/** How the direct-code host's majority is doing (Phase K). */
export type NetMajority = { isActive: boolean; connected: number; total: number };

/** A player missing from the game: for `haceMs` when it was learnt, at `visto` (local clock). */
export type SeenAbsentee = AbsentPlayer & { seen: number };

/**
 * **The online game** on screen: this app's role, the code to invite (the host), who is in the
 * room and how the connection is doing. It is filled by
 * `features/table/net/net-connection.ts` with what Rust says (`net_state` and the `net://notice`
 * notices).
 */
type NetStore = {
	role: NetRole | null;
	code: string | null;
	room: RoomMember[];
	started: boolean;
	connection: ConnectionState;
	/** The reconnection attempt in progress (1–5). */
	attempt: number;
	/**
	 * What must be added to the local time (`Date.now()`) to get the host's (E10): the turn timer
	 * counts from theirs.
	 */
	offsetMs: number;
	/** How each player's link with the host is doing (RTT and path). */
	links: PlayerLink[];
	/** The players not connected to the host (G8). */
	absentees: SeenAbsentee[];
	/** Who is being tried while looking for another host (Phase K). */
	candidate: PlayerId | null;
	/** If this app is the host: how many are connected and whether play is possible. */
	majority: NetMajority | null;
	/**
	 * Until when (`Date.now()`) the app counts as «coming back» after returning from the
	 * background: a connection that dropped while asleep is shown as «reconnecting», not as an
	 * error (0: not coming back).
	 */
	returningUntil: number;
	set: (changes: Partial<Omit<NetStore, "set" | "forget">>) => void;
	forget: () => void;
};

const EMPTY = {
	role: null,
	code: null,
	room: [],
	started: false,
	connection: "conectada" as const,
	attempt: 0,
	offsetMs: 0,
	links: [] as PlayerLink[],
	absentees: [] as SeenAbsentee[],
	candidate: null as PlayerId | null,
	majority: null as NetMajority | null,
	returningUntil: 0,
};

export const useNet = create<NetStore>((set) => ({
	...EMPTY,
	set: (changes) => set(changes),
	forget: () => set(EMPTY),
}));
