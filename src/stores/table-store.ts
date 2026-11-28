import { create } from "zustand";
import type { CardId } from "@/bindings/CardId";
import type { CardView } from "@/bindings/CardView";
import type { Event } from "@/bindings/Event";
import type { Format } from "@/bindings/Format";
import type { GeneralView } from "@/bindings/GeneralView";
import type { Options } from "@/bindings/Options";
import type { PlayerId } from "@/bindings/PlayerId";
import type { PlayerView } from "@/bindings/PlayerView";
import type { TableView } from "@/bindings/TableView";
import type { Variants } from "@/bindings/Variants";
import type { ViewPatch } from "@/bindings/ViewPatch";
import type { ZoneRef } from "@/bindings/ZoneRef";
import type { ZoneView } from "@/bindings/ZoneView";
import { useOriginals, withOriginals } from "./originals-store";

/**
 * **La mesa en pantalla.** Guarda la vista que manda Rust (`mesa::vista`)
 * normalizada —cartas, zonas y jugadores por clave— y le aplica los parches
 * tal cual llegan, sin recalcular nada: lo que se ve lo decide Rust. Si un
 * parche no sigue al anterior (`version`), se pide la vista entera.
 *
 * Aparte, lo que es solo de la pantalla (selección, carta bajo el ratón,
 * registro de lo que va pasando), que nunca viaja a Rust.
 */

/** La clave de una zona en el store. */
export function zoneKey(z: ZoneRef): string {
	return z.tipo === "de" ? `${z.jugador}:${z.zona}` : `c:${z.zona}`;
}

export type Table = {
	version: number;
	yo: PlayerId | null;
	formato: Format | null;
	variantes: Variants | null;
	opciones: Options | null;
	cartas: Record<number, CardView>;
	zonas: Record<string, ZoneView>;
	jugadores: Record<number, PlayerView>;
	/** El orden de los asientos. */
	asientos: PlayerId[];
	general: GeneralView | null;
};

export const EMPTY_TABLE: Table = {
	version: -1,
	yo: null,
	formato: null,
	variantes: null,
	opciones: null,
	cartas: {},
	zonas: {},
	jugadores: {},
	asientos: [],
	general: null,
};

/** La mesa entera desde una vista. */
export function fromView(v: TableView): Table {
	const cards: Record<number, CardView> = {};
	const originals = useOriginals.getState();
	for (const c of v.cartas) cards[c.id] = withOriginals(c, originals);
	const zones: Record<string, ZoneView> = {};
	for (const z of v.zonas) zones[zoneKey(z.zona)] = z;
	const players: Record<number, PlayerView> = {};
	for (const j of v.jugadores) players[j.id] = j;
	return {
		version: v.version,
		yo: v.yo,
		formato: v.formato,
		variantes: v.variantes,
		opciones: v.opciones,
		cartas: cards,
		zonas: zones,
		jugadores: players,
		asientos: v.jugadores.map((j) => j.id),
		general: v.general,
	};
}

/**
 * Aplica un parche. Solo se copia lo que cambia (así una carta que no se
 * tocó sigue siendo el mismo objeto y su componente no se repinta). Si el
 * parche no sigue a la versión que hay, `null`: hay que pedir la vista.
 */
export function withPatch(m: Table, p: ViewPatch): Table | null {
	if (p.version !== m.version + 1) return null;
	let cards = m.cartas;
	if (p.cartas.length > 0 || p.quitadas.length > 0) {
		cards = { ...m.cartas };
		for (const id of p.quitadas) delete cards[id];
		const originals = useOriginals.getState();
		for (const c of p.cartas) cards[c.id] = withOriginals(c, originals);
	}
	let zones = m.zonas;
	if (p.zonas.length > 0) {
		zones = { ...m.zonas };
		for (const z of p.zonas) zones[zoneKey(z.zona)] = z;
	}
	let players = m.jugadores;
	if (p.jugadores.length > 0) {
		players = { ...m.jugadores };
		for (const j of p.jugadores) players[j.id] = j;
	}
	return {
		...m,
		version: p.version,
		cartas: cards,
		zonas: zones,
		jugadores: players,
		general: p.general ?? m.general,
	};
}

/** Lo que se apunta de cada evento para el registro (los últimos). */
export const MAX_LOG = 500;

type TableStore = Table & {
	/** Hay una partida abierta y la pantalla está suscrita. */
	activa: boolean;
	/** Los últimos eventos, para el registro. */
	registro: Event[];
	/** Selección de cartas en la pantalla. */
	seleccion: CardId[];
	/** La carta bajo el ratón (vista grande). */
	sobre: CardId | null;
	/** La carta que se inspecciona (detalle con su texto). */
	inspeccion: CardId | null;
	/**
	 * De quién es el tablero que se ve (`null`: el propio). En red, para mirar
	 * el de un rival; los tableros a la vez llegan con la Fase G.
	 */
	mirando: PlayerId | null;
	/**
	 * La vista entera. Con `registro` (al suscribirse, deshacer o reiniciar)
	 * también cambia el registro: lo deshecho y lo de antes ya no sale.
	 */
	recibirVista: (v: TableView, log?: Event[]) => void;
	/** Aplica un parche; devuelve `false` si hay que pedir la vista. */
	recibirParche: (p: ViewPatch, ev: Event) => boolean;
	cerrar: () => void;
	seleccionar: (ids: CardId[]) => void;
	alternar: (id: CardId) => void;
	setSobre: (id: CardId | null) => void;
	inspeccionar: (id: CardId | null) => void;
	mirar: (j: PlayerId | null) => void;
	/** Pone al día las caras de las cartas con el modo «originales» (E9). */
	reaplicarOriginales: () => void;
};

export const useTable = create<TableStore>((set, get) => ({
	...EMPTY_TABLE,
	activa: false,
	registro: [],
	seleccion: [],
	sobre: null,
	inspeccion: null,
	mirando: null,
	recibirVista: (v, log) => {
		const m = fromView(v);
		set({
			...(log ? { registro: log.slice(-MAX_LOG) } : {}),
			...m,
			activa: true,
			seleccion: get().seleccion.filter((id) => id in m.cartas),
			// Otra partida (o deshacer) reutiliza ids: lo de debajo del ratón no vale.
			sobre: !log && m.cartas[get().sobre ?? -1] ? get().sobre : null,
		});
	},
	recibirParche: (p, ev) => {
		const m = withPatch(get(), p);
		if (!m) return false;
		const log = [...get().registro, ev];
		if (log.length > MAX_LOG) log.splice(0, log.length - MAX_LOG);
		const removed = new Set(p.quitadas);
		set({
			...m,
			registro: log,
			seleccion: get().seleccion.filter((id) => !removed.has(id)),
			sobre: get().sobre !== null && removed.has(get().sobre as number) ? null : get().sobre,
		});
		return true;
	},
	cerrar: () => {
		useOriginals.getState().limpiar();
		set({
			...EMPTY_TABLE,
			activa: false,
			registro: [],
			seleccion: [],
			sobre: null,
			inspeccion: null,
			mirando: null,
		});
	},
	seleccionar: (selection) => set({ seleccion: selection }),
	alternar: (id) => {
		const s = get().seleccion;
		set({ seleccion: s.includes(id) ? s.filter((x) => x !== id) : [...s, id] });
	},
	setSobre: (hovered) => set({ sobre: hovered }),
	inspeccionar: (inspection) => set({ inspeccion: inspection }),
	mirar: (j) => set({ mirando: j === get().yo ? null : j, seleccion: [] }),
	reaplicarOriginales: () => {
		const originals = useOriginals.getState();
		const cards = get().cartas;
		let fresh: Record<number, CardView> | null = null;
		for (const c of Object.values(cards)) {
			const n = withOriginals(c, originals);
			if (n !== c) {
				fresh ??= { ...cards };
				fresh[c.id] = n;
			}
		}
		if (fresh) set({ cartas: fresh });
	},
}));

/** De quién es el tablero que se ve: el que se mira o el propio. */
export function boardOf(m: Pick<TableStore, "mirando" | "yo">): PlayerId {
	return m.mirando ?? m.yo ?? 0;
}

/** Un array vacío que es siempre el mismo (los selectores no deben crear uno nuevo). */
export const NONE: never[] = [];

/** Las cartas de una zona, en orden (las que se ven). */
export function cardsIn(m: Pick<Table, "zonas">, z: ZoneRef): CardId[] {
	return m.zonas[zoneKey(z)]?.cartas ?? NONE;
}

/** Cuántas cartas hay en una zona (se vean o no). */
export function countIn(m: Pick<Table, "zonas">, z: ZoneRef): number {
	return m.zonas[zoneKey(z)]?.cuantas ?? 0;
}
