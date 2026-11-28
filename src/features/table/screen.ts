import { create } from "zustand";
import type { CardId } from "@/bindings/CardId";
import type { Note } from "@/bindings/Note";
import type { PlayerId } from "@/bindings/PlayerId";
import type { Side } from "@/bindings/Side";
import type { Zone } from "@/bindings/Zone";

/**
 * **El estado de pantalla de la mesa** que no es de la partida: el diálogo
 * abierto, el modo de elegir objetivo (adjuntar, flechas), el arrastre en
 * curso y la zona bajo el ratón (para los atajos de la biblioteca).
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
	/** Escribir una nota (suelta o atada a `carta`) o cambiar `nota`. */
	| { tipo: "nota"; carta: CardId | null; nota?: Note }
	| { tipo: "tapete" }
	/** Los ajustes de la mesa sin salir de la partida. */
	| { tipo: "ajustes" }
	/** Mis flechas, para quitar solo una (clic derecho en el campo vacío). */
	| { tipo: "flechas" };

/** El ancho del panel lateral, en px (la vista grande se aparta de él). */
export const PANEL_WIDTH = 320;

/** El panel de al lado de la mesa: el registro, el chat o las notas (`null`: cerrado). */
export type TablePanel = "registro" | "chat" | "notas";

/** Las pantallas completas del móvil: la mano entera y la vida (`null`: ninguna). */
export type MobileLayer = "mano" | "vida";

/** Elegir con el siguiente clic la carta (o jugador) a la que se adjunta o apunta. */
export type TargetingMode =
	| { tipo: "adjuntar"; carta: CardId }
	| {
			tipo: "flecha";
			de: CardId;
			flecha: "ataque" | "objetivo";
			/** «En conjunto»: las demás elegidas, cada una con su flecha al mismo objetivo. */
			con?: CardId[];
	  }
	/** Atar esta nota a la carta del campo que se pulse. */
	| { tipo: "nota"; nota: number };

export type Drag = {
	ids: CardId[];
	/** Lo que va con ellas sin llevarlo el puntero: sus adjuntas y amontonadas. */
	con: CardId[];
	/** De dónde salen (para devolverlas a su sitio si no se sueltan en ninguno). */
	desde: "campo" | "mano" | "zona";
	/** El puntero ahora, relativo al tablero. */
	x: number;
	y: number;
	/** El puntero al empezar. */
	x0: number;
	y0: number;
	/**
	 * Ya se soltó: se sigue pintando donde se soltó hasta que llega la carta a su
	 * sitio (el movimiento va y vuelve por Rust), para que no desaparezca un
	 * momento ni aparezca en el de antes.
	 */
	soltado?: boolean;
	/** Se soltó en el campo (se pinta con el tamaño de una carta de campo). */
	alCampo?: boolean;
};

type ScreenState = {
	dialogo: TableDialog | null;
	modo: TargetingMode | null;
	arrastre: Drag | null;
	/** La zona bajo el ratón (biblioteca, cementerio…), para los atajos. */
	zonaSobre: Zone | null;
	/** Sube cada vez que se cambia el tapete, para que el tablero lo relea. */
	tapeteCambiado: number;
	/** El panel lateral abierto (registro, chat o notas). */
	panel: TablePanel | null;
	/** En el móvil, la pantalla completa abierta (la mano o la vida). */
	capa: MobileLayer | null;
	/**
	 * En una partida local, el jugador cuya mano se ha destapado con la cortina
	 * (el que responde fuera de su turno). Cambiar de jugador la vuelve a tapar.
	 */
	manoMostrada: PlayerId | null;
	/** La carta del fantasma (por nombre) que se señala, para verla en grande. */
	fantasma: string | null;
	/** La flecha (su sitio en `general.flechas`) que se señala en «Mis flechas»: resalta en la mesa. */
	flechaResaltada: number | null;
	setFlechaResaltada: (i: number | null) => void;
	/**
	 * El tablero está cambiando de tamaño (la ventana, el reparto entre mesas,
	 * un panel): las cartas van a su sitio nuevo sin deslizarse, o se quedan
	 * detrás de la mesa y parece que tiemblan.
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

/** Pide un número con un diálogo pequeño y hace algo con él. */
export function askNumber(title: string, initial: number, perform: (n: number) => void) {
	useScreen.getState().abrir({ tipo: "numero", titulo: title, inicial: initial, hacer: perform });
}
