import { create } from "zustand";
import type { ArrowKind } from "@/bindings/ArrowKind";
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
	| { kind: "numero"; title: string; initial: number; run: (n: number) => void }
	| { kind: "texto"; title: string; max: number; run: (text: string) => void }
	| { kind: "contador"; cards: CardId[]; temporal?: boolean }
	| { kind: "editarContadores"; card: CardId }
	| { kind: "pt"; card: CardId }
	| { kind: "etiqueta"; card: CardId }
	| {
			kind: "mirar";
			source: PlayerId;
			n: number;
			from: Side;
			mode: "mirar" | "escrutar" | "vigilar";
	  }
	| { kind: "buscar"; source: PlayerId; filter: "todo" | "tierra" }
	| { kind: "revelar"; preset?: "descubrir" | "cascada" }
	| { kind: "zona"; player: PlayerId; zone: Zone }
	| { kind: "fichas"; to?: PlayerId }
	| { kind: "azar" }
	| { kind: "terminar" }
	| { kind: "danoComandante" }
	| { kind: "atajos" }
	/** Write a note (loose or attached to `carta`) or change `nota`. */
	| { kind: "nota"; card: CardId | null; note?: Note }
	| { kind: "tapete" }
	/** The table settings without leaving the game. */
	| { kind: "ajustes" }
	/** My arrows, to remove just one (right click on the empty battlefield). */
	| { kind: "flechas" };

/** The side panel's width, in px (the large view moves out of its way). */
export const PANEL_WIDTH = 320;

/** The panel beside the table: the log, chat or notes (`null`: closed). */
export type TablePanel = "registro" | "chat" | "notas";

/** The mobile full screens: the whole hand and life (`null`: none). */
export type MobileLayer = "mano" | "vida";

/** Choose with the next click the card (or player) to attach or point to. */
export type TargetingMode =
	| { kind: "adjuntar"; card: CardId }
	| {
			kind: "flecha";
			source: CardId;
			arrow: ArrowKind;
			/** "Together": the other chosen ones, each with its arrow to the same target. */
			others?: CardId[];
	  }
	/** Attach this note to the battlefield card that gets clicked. */
	| { kind: "nota"; note: number };

export type Drag = {
	ids: CardId[];
	/** What goes with them without the pointer carrying it: their attached and stacked cards. */
	others: CardId[];
	/** Where they come from (to return them to their place if not dropped anywhere). */
	from: "campo" | "mano" | "zona";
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
	dropped?: boolean;
	/** It was dropped on the battlefield (painted at a battlefield card's size). */
	toBattlefield?: boolean;
};

type ScreenState = {
	dialog: TableDialog | null;
	mode: TargetingMode | null;
	dragging: Drag | null;
	/** The zone under the mouse (library, graveyard…), for the shortcuts. */
	zoneOver: Zone | null;
	/** Increases every time the playmat changes, so that the board rereads it. */
	playmatChanged: number;
	/** The open side panel (log, chat or notes). */
	panel: TablePanel | null;
	/** On mobile, the open full screen (hand or life). */
	layer: MobileLayer | null;
	/**
	 * In a local game, the player whose hand has been uncovered with the curtain
	 * (the one responding outside their turn). Switching players covers it again.
	 */
	shownHand: PlayerId | null;
	/** The ghost's card (by name) being pointed at, to see it large. */
	ghost: string | null;
	/** The arrow (its place in `general.flechas`) pointed at in "My arrows": highlighted on the table. */
	highlightedArrow: number | null;
	setHighlightedArrow: (i: number | null) => void;
	/**
	 * The board is changing size (the window, the split between tables, a panel): the
	 * cards go to their new place without sliding, or they lag behind the table and
	 * seem to tremble.
	 */
	resizing: boolean;
	setResizing: (on: boolean) => void;
	notifyPlaymat: () => void;
	setGhost: (name: string | null) => void;
	open: (d: TableDialog | null) => void;
	setPanel: (p: TablePanel | null) => void;
	setLayer: (c: MobileLayer | null) => void;
	showHand: (j: PlayerId | null) => void;
	setMode: (m: TargetingMode | null) => void;
	setDragging: (a: Drag | null) => void;
	setZoneOver: (z: Zone | null) => void;
};

export const useScreen = create<ScreenState>((set) => ({
	dialog: null,
	mode: null,
	dragging: null,
	zoneOver: null,
	playmatChanged: 0,
	panel: null,
	layer: null,
	shownHand: null,
	ghost: null,
	highlightedArrow: null,
	setHighlightedArrow: (highlightedArrow) => set({ highlightedArrow: highlightedArrow }),
	resizing: false,
	setResizing: (resizing) => set({ resizing: resizing }),
	setGhost: (ghost) => set({ ghost: ghost }),
	notifyPlaymat: () => set((s) => ({ playmatChanged: s.playmatChanged + 1 })),
	open: (dialog) => set({ dialog: dialog }),
	setPanel: (panel) => set({ panel }),
	setLayer: (layer) => set({ layer: layer }),
	showHand: (shownHand) => set({ shownHand: shownHand }),
	setMode: (mode) => set({ mode: mode }),
	setDragging: (drag) => set({ dragging: drag }),
	setZoneOver: (hoveredZone) => set({ zoneOver: hoveredZone }),
}));

/** Asks for a number with a small dialog and does something with it. */
export function askNumber(title: string, initial: number, perform: (n: number) => void) {
	useScreen.getState().open({ kind: "numero", title: title, initial: initial, run: perform });
}
