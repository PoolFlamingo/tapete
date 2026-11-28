import { create } from "zustand";
import type { AbsentPlayer } from "@/bindings/AbsentPlayer";
import type { NetRole } from "@/bindings/NetRole";
import type { PlayerId } from "@/bindings/PlayerId";
import type { PlayerLink } from "@/bindings/PlayerLink";
import type { RoomMember } from "@/bindings/RoomMember";

/** Cómo va la conexión con la partida en red (para el aviso de la mesa). */
export type ConnectionState = "conectada" | "reconectando" | "buscando" | "perdida";

/** Cómo va la mayoría del anfitrión de código directo (Fase K). */
export type NetMajority = { activa: boolean; conectados: number; total: number };

/** Un jugador que falta de la partida: desde hace `haceMs` cuando se supo, en `visto` (reloj de aquí). */
export type SeenAbsentee = AbsentPlayer & { visto: number };

/**
 * **La partida en red** en pantalla: el papel de esta app, el código para
 * invitar (el anfitrión), quién hay en la sala y cómo va la conexión. Lo
 * llena `features/mesa/red/conexion-red.ts` con lo que dice Rust
 * (`net_state` y los avisos `red://aviso`).
 */
type NetStore = {
	papel: NetRole | null;
	codigo: string | null;
	sala: RoomMember[];
	empezada: boolean;
	conexion: ConnectionState;
	/** El intento de reconexión en curso (1–5). */
	intento: number;
	/**
	 * Lo que hay que sumar a la hora de aquí (`Date.now()`) para tener la del
	 * anfitrión (E10): el temporizador del turno cuenta desde la suya.
	 */
	desfaseMs: number;
	/** Cómo va el enlace de cada jugador con el anfitrión (RTT y camino). */
	enlaces: PlayerLink[];
	/** Los jugadores que no están conectados con el anfitrión (G8). */
	ausentes: SeenAbsentee[];
	/** Con quién se prueba mientras se busca otro anfitrión (Fase K). */
	candidato: PlayerId | null;
	/** Si esta app es el anfitrión: cuántos hay conectados y si se juega. */
	mayoria: NetMajority | null;
	/**
	 * Hasta cuándo (`Date.now()`) cuenta como «volviendo» la app tras volver de
	 * segundo plano: una conexión que se cortó mientras dormía se enseña como
	 * «reconectando», no como un error (0: no se vuelve).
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
