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
 * **The table on screen.** It keeps the view Rust sends (`mesa::view`) normalised —cards, zones
 * and players by key— and applies the patches as they arrive, without recalculating anything:
 * Rust decides what is seen. If a patch does not follow the previous one (`version`), the whole
 * view is requested.
 *
 * Separately, what belongs only to the screen (selection, card under the mouse, log of what is
 * happening), which never travels to Rust.
 */

/** A zone's key in the store. */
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
	/** The seat order. */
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

/** The whole table from a view. */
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
 * Applies a patch. Only what changes is copied (so an untouched card is still the same object
 * and its component does not re-render). If the patch does not follow the current version,
 * `null`: the view has to be requested.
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

/** What is recorded of each event for the log (the latest ones). */
export const MAX_LOG = 500;

type TableStore = Table & {
	/** There is an open game and the screen is subscribed. */
	activa: boolean;
	/** The latest events, for the log. */
	registro: Event[];
	/** Card selection on screen. */
	seleccion: CardId[];
	/** The card under the mouse (large view). */
	sobre: CardId | null;
	/** The card being inspected (detail with its text). */
	inspeccion: CardId | null;
	/**
	 * Whose board is shown (`null`: one's own). Online, to look at an opponent's; simultaneous
	 * boards come with Phase G.
	 */
	mirando: PlayerId | null;
	/**
	 * The whole view. With `registro` (on subscribing, undoing or restarting) the log changes too:
	 * what was undone and what came before no longer shows.
	 */
	recibirVista: (v: TableView, log?: Event[]) => void;
	/** Applies a patch; returns `false` if the view has to be requested. */
	recibirParche: (p: ViewPatch, ev: Event) => boolean;
	cerrar: () => void;
	seleccionar: (ids: CardId[]) => void;
	alternar: (id: CardId) => void;
	setSobre: (id: CardId | null) => void;
	inspeccionar: (id: CardId | null) => void;
	mirar: (j: PlayerId | null) => void;
	/** Updates the card faces with the «originals» mode (E9). */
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
			// Another game (or undo) reuses ids: whatever is under the mouse is no longer valid.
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

/** Whose board is shown: the one being looked at or one's own. */
export function boardOf(m: Pick<TableStore, "mirando" | "yo">): PlayerId {
	return m.mirando ?? m.yo ?? 0;
}

/** An empty array that is always the same one (selectors must not create a new one). */
export const NONE: never[] = [];

/** A zone's cards, in order (those that are visible). */
export function cardsIn(m: Pick<Table, "zonas">, z: ZoneRef): CardId[] {
	return m.zonas[zoneKey(z)]?.cartas ?? NONE;
}

/** How many cards there are in a zone (visible or not). */
export function countIn(m: Pick<Table, "zonas">, z: ZoneRef): number {
	return m.zonas[zoneKey(z)]?.cuantas ?? 0;
}
