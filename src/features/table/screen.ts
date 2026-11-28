import { create } from "zustand";
import type { CardId } from "@/bindings/CardId";
import type { Note } from "@/bindings/Note";
import type { PlayerId } from "@/bindings/PlayerId";
import type { Side } from "@/bindings/Side";
import type { Zone } from "@/bindings/Zone";

/**
 * **The table's screen state** that is not part of the game: the open dialog, the
 * target-choosing mode (attach, arrows), the drag in progress and the zone under
 * the mouse (for the library shortcuts).
 */

export type TableDialog =
	| { tipo: "numero"; titulo: string; inicial: number; hacer: (n: number) => void }
	| { tipo: "texto"; titulo: string; max: number; hacer: (text: string) => void }
	| { tipo: "contador"; cartas: CardId[]; temporal?: boolean }
	| { tipo: "editarContadores"; carta: CardId }
	| { tipo: "pt"; carta: CardId }
	| { tipo: "etiqueta"; carta: CardId }
	| { tipo: "mirar"; de: PlayerId; n: number; desde: Side; modo: "mirar" | "escrutar" | "vigilar" }
	| { tipo: "buscar"; de: PlayerId; filtro: "todo" | "tierra" }
	| { tipo: "revelar"; preset?: "descubrir" | "cascada" }
	| { tipo: "zona"; jugador: PlayerId; zona: Zone }
	| { tipo: "fichas"; para?: PlayerId }
	| { tipo: "azar" }
	| { tipo: "terminar" }
	| { tipo: "danoComandante" }
	| { tipo: "atajos" }
	/** Write a note (loose or attached to `carta`) or change `nota`. */
	| { tipo: "nota"; carta: CardId | null; nota?: Note }
	| { tipo: "tapete" }
	/** The table settings without leaving the game. */
	| { tipo: "ajustes" }
	/** My arrows, to remove just one (right click on the empty battlefield). */
	| { tipo: "flechas" };

/** The side panel's width, in px (the large view moves out of its way). */
export const PANEL_WIDTH = 320;

/** The panel beside the table: the log, chat or notes (`null`: closed). */
export type TablePanel = "registro" | "chat" | "notas";

/** The mobile full screens: the whole hand and life (`null`: none). */
export type MobileLayer = "mano" | "vida";

/** Choose with the next click the card (or player) to attach or point to. */
export type TargetingMode =
	| { tipo: "adjuntar"; carta: CardId }
	| {
			tipo: "flecha";
			de: CardId;
			flecha: "ataque" | "objetivo";
			/** "Together": the other chosen ones, each with its arrow to the same target. */
			con?: CardId[];
	  }
	/** Attach this note to the battlefield card that gets clicked. */
	| { tipo: "nota"; nota: number };

export type Drag = {
	ids: CardId[];
	/** What goes with them without the pointer carrying it: their attached and stacked cards. */
	con: CardId[];
	/** Where they come from (to return them to their place if not dropped anywhere). */
	desde: "campo" | "mano" | "zona";
	/** The pointer now, relative to the board. */
	x: number;
	y: number;
	/** The pointer at the start. */
	x0: number;
	y0: number;
	/**
	 * Already dropped: it keeps being painted where it was dropped until the card
	 * reaches its place (the move goes to Rust and back), so that it neither
	 * disappears for a moment nor appears in the previous one.
	 */
	soltado?: boolean;
	/** It was dropped on the battlefield (painted at a battlefield card's size). */
	alCampo?: boolean;
};

type ScreenState = {
	dialogo: TableDialog | null;
	modo: TargetingMode | null;
	arrastre: Drag | null;
	/** The zone under the mouse (library, graveyard…), for the shortcuts. */
	zonaSobre: Zone | null;
	/** Increases every time the playmat changes, so that the board rereads it. */
	tapeteCambiado: number;
	/** The open side panel (log, chat or notes). */
	panel: TablePanel | null;
	/** On mobile, the open full screen (hand or life). */
	capa: MobileLayer | null;
	/**
	 * In a local game, the player whose hand has been uncovered with the curtain
	 * (the one responding outside their turn). Switching players covers it again.
	 */
	manoMostrada: PlayerId | null;
	/** The ghost's card (by name) being pointed at, to see it large. */
	fantasma: string | null;
	/** The arrow (its place in `general.flechas`) pointed at in "My arrows": highlighted on the table. */
	flechaResaltada: number | null;
	setFlechaResaltada: (i: number | null) => void;
	/**
	 * The board is changing size (the window, the split between tables, a panel): the
	 * cards go to their new place without sliding, or they lag behind the table and
	 * seem to tremble.
	 */
	redimensionando: boolean;
	setRedimensionando: (on: boolean) => void;
	avisarTapete: () => void;
	setFantasma: (name: string | null) => void;
	abrir: (d: TableDialog | null) => void;
	setPanel: (p: TablePanel | null) => void;
	setCapa: (c: MobileLayer | null) => void;
	mostrarMano: (j: PlayerId | null) => void;
	setModo: (m: TargetingMode | null) => void;
	setArrastre: (a: Drag | null) => void;
	setZonaSobre: (z: Zone | null) => void;
};

export const useScreen = create<ScreenState>((set) => ({
	dialogo: null,
	modo: null,
	arrastre: null,
	zonaSobre: null,
	tapeteCambiado: 0,
	panel: null,
	capa: null,
	manoMostrada: null,
	fantasma: null,
	flechaResaltada: null,
	setFlechaResaltada: (highlightedArrow) => set({ flechaResaltada: highlightedArrow }),
	redimensionando: false,
	setRedimensionando: (resizing) => set({ redimensionando: resizing }),
	setFantasma: (ghost) => set({ fantasma: ghost }),
	avisarTapete: () => set((s) => ({ tapeteCambiado: s.tapeteCambiado + 1 })),
	abrir: (dialog) => set({ dialogo: dialog }),
	setPanel: (panel) => set({ panel }),
	setCapa: (layer) => set({ capa: layer }),
	mostrarMano: (shownHand) => set({ manoMostrada: shownHand }),
	setModo: (mode) => set({ modo: mode }),
	setArrastre: (drag) => set({ arrastre: drag }),
	setZonaSobre: (hoveredZone) => set({ zonaSobre: hoveredZone }),
}));

/** Asks for a number with a small dialog and does something with it. */
export function askNumber(title: string, initial: number, perform: (n: number) => void) {
	useScreen.getState().abrir({ tipo: "numero", titulo: title, inicial: initial, hacer: perform });
}
