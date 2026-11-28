import { create } from "zustand";
import type { ImagePolicy } from "@/bindings/ImagePolicy";
import type { Intensity } from "@/bindings/Intensity";
import type { BoardLayoutConfig } from "@/features/table/board-layout";
import type { Intensity3d } from "@/features/table/depth";
import { currentFormFactor } from "@/lib/form-factor";
import type { ThumbnailWidth } from "@/lib/image-url";

/**
 * Screen state that does not belong to the deck: zoom, selection, open dialogs, the footer's
 * last action and the list preferences (language, image policy…), the latter remembered on
 * this computer.
 */
type Preferences = {
	lang: string;
	imagePolicy: ImagePolicy;
	addTokens: boolean;
	calidadVista: ThumbnailWidth;
	pedirConfirmacionAlCargar: boolean;
	zoom: number;
	infoCarta: boolean;
	/** Look for and download new versions by itself (at startup and every few hours). */
	actualizarSola: boolean;
	/** In Design, the arrows also go through each card's copies. */
	disenarCopias: boolean;
	/** The screens whose tutorial has already appeared (it only appears by itself the first time). */
	tutorialesVistos: View[];
	/** Settings > Table. */
	mesa: TablePreferences;
};

/**
 * How dice and coins are painted: 3D (three.js and physics), CSS 3D (low poly, without WebGL),
 * 2D or the best the machine can handle.
 */
export type DiceLevel = "auto" | "3d" | "css" | "2d";

/** The game table settings (Settings > Table). */
export type TablePreferences = {
	/** Size of the battlefield cards, in % (25–200). */
	tamanoCartas: number;
	/** Image width of the battlefield cards. */
	calidad: 146 | 244 | 488;
	/** Width of the large view on hover, in px. */
	vistaGrande: number;
	/** The status panel next to the large view. */
	panelEstado: boolean;
	reducirAnimaciones: boolean;
	sombras: boolean;
	/** 3D effect: the dragged card lifts and tilts, and the hand has depth. */
	efecto3d: boolean;
	/** How noticeable the 3D effect is (`PRESETS_3D` in `features/table/depth.ts`). */
	intensidad3d: Intensity3d;
	/** Frame counter (debugging). */
	fps: boolean;
	/** How rolls are painted. */
	dados: DiceLevel;
	/** Volume of the table sounds (0–100). */
	volumen: number;
	/** Sound on rolling dice and flipping coins. */
	sonidoDados: boolean;
	/** Card sounds: shuffle, draw, tap and play. */
	sonidoCartas: boolean;
	/** Sound on passing the turn and when it is yours. */
	sonidoTurno: boolean;
	/** Sound of chat messages and notices and of the sparring ghost. */
	sonidoChat: boolean;
	/** In a replay, let cards and turn make sounds and show each step's dice. */
	efectosRepeticion: boolean;
	/** The sparring intensity solo play starts with. */
	sparring: Intensity;
	/** Whether the sparring «How it works» card has already been shown. */
	sparringVisto: boolean;
	/** Holding the left button opens the card menu. */
	clicSostenido: boolean;
	/** When attaching an aura or equipment with a fixed «+N/+N», offer to add it. */
	ofrecerBono: boolean;
	/** The ghost's life in solo play. */
	fantasma: boolean;
	/** How many imagined opponents a solo game starts with. */
	rivalesFantasma: number;
	/** Online: send the cursor and the dragged card, and see the others'. */
	movimientoEnVivo: boolean;
	/** On a phone, switch to watching the player whose turn it is («Focus the active player»). */
	seguirTurnoLocal: boolean;
	/** On desktop, switch to watching the player whose turn it is (off by default). */
	seguirTurnoEscritorio: boolean;
	/** The table's top bar, hidden (a tab remains to bring it back). */
	barraOculta: boolean;
	/** With several players, the roulette that shows who got to start. */
	ruletaEmpieza: boolean;
	/** The player counters shown next to the life total. */
	trackers: string[];
	/** How the boards are laid out, remembered by number of players. */
	disposicion: Record<number, BoardLayoutConfig>;
	/** Hand-written card counters that are not in the catalogue (latest first). */
	contadoresPropios: string[];
	/** Favourite card counters (from the catalogue or custom), at the top of «Add counter». */
	contadoresFavoritos: string[];
};

export const DEFAULT_TABLE_PREFS: TablePreferences = {
	tamanoCartas: 100,
	calidad: 244,
	vistaGrande: 320,
	panelEstado: true,
	reducirAnimaciones: false,
	sombras: true,
	efecto3d: false,
	intensidad3d: "media",
	fps: false,
	dados: "auto",
	volumen: 60,
	sonidoDados: true,
	sonidoCartas: true,
	sonidoTurno: true,
	sonidoChat: true,
	efectosRepeticion: true,
	sparring: "apagado",
	sparringVisto: false,
	clicSostenido: false,
	ofrecerBono: true,
	fantasma: true,
	rivalesFantasma: 1,
	movimientoEnVivo: true,
	seguirTurnoLocal: true,
	seguirTurnoEscritorio: false,
	barraOculta: false,
	ruletaEmpieza: true,
	trackers: [],
	disposicion: {},
	contadoresPropios: [],
	contadoresFavoritos: [],
};

/**
 * The table's factory settings, depending on whether it is played with a finger. With a finger
 * (tablet and phone) shadows are off and dice are in CSS 3D, which hold up on more modest
 * devices than 3D with physics; image quality stays at 244 (mobile plan, M3.9). They are only
 * the starting point: what the person has saved rules.
 */
export function defaultTablePrefs(touch: boolean): TablePreferences {
	return touch ? { ...DEFAULT_TABLE_PREFS, sombras: false, dados: "css" } : DEFAULT_TABLE_PREFS;
}

/** The dialogs opened from the cards or the bars. */
export type DialogName =
	| { tipo: "editar"; id: string }
	| { tipo: "variante"; id: string }
	| { tipo: "vincular"; id: string }
	/** Batch review: of the cards `ids` or, without them, of the whole deck. */
	/** `ids`: the selection, if there is one; `soloSeleccion`: start limited to it
	 *  (it can be changed to the whole deck in the dialog). */
	| { tipo: "vincularLote"; ids?: string[]; soloSeleccion?: boolean }
	/** `en`: position where it goes in; `hueco`: blank slot the card replaces. */
	| { tipo: "anadir"; en?: number; hueco?: string; cambiar?: string }
	| { tipo: "moverA"; ids: string[] }
	| { tipo: "fichas" }
	| { tipo: "sets" }
	| { tipo: "estadisticas" }
	/** Card editor: collections; fonts, packs and symbols; crop art. */
	| { tipo: "colecciones" }
	| { tipo: "recursosDiseno" }
	| { tipo: "disenarDeck" }
	| { tipo: "exportarPng" };

export type View = "deck" | "biblioteca" | "buscar" | "disenar" | "mesa";

type UiStore = Preferences & {
	vista: View;
	/** The open tutorial (a screen's), if there is one. */
	tutorial: View | null;
	/** Opens a screen's tutorial (and records it as seen) or closes it. */
	abrirTutorial: (v: View | null) => void;
	setVista: (v: View) => void;
	/** The card being designed (a copy's id) in the «Design» view. */
	disenando: string | null;
	disenar: (id: string | null) => void;
	verReversos: boolean;
	seleccion: string[];
	/** Last card clicked, to select a range with Shift. */
	ancla: string | null;
	dialogo: DialogName | null;
	/** The last thing that happened, for the footer («PDF saved (6 pages)»). */
	ultimaAccion: string | null;
	setZoom: (z: number) => void;
	setVerReversos: (b: boolean) => void;
	setInfoCarta: (b: boolean) => void;
	/** Turns the editor on or off; turning it off leaves «Design» and its dialogs. */
	seleccionar: (ids: string[], anchor?: string | null) => void;
	abrir: (d: DialogName | null) => void;
	anunciar: (text: string | null) => void;
	setPreferencia: <K extends keyof Preferences>(k: K, v: Preferences[K]) => void;
	setMesa: (change: Partial<TablePreferences>) => void;
};

const STORAGE_KEY = "proxybuilder.preferencias";

export const ZOOM_MIN = 0.4;
export const ZOOM_MAX = 2.5;

const DEFAULTS: Preferences = {
	lang: "en",
	imagePolicy: "withImage",
	addTokens: false,
	calidadVista: 488,
	pedirConfirmacionAlCargar: true,
	zoom: 0.8,
	infoCarta: false,
	actualizarSola: true,
	disenarCopias: false,
	tutorialesVistos: [],
	mesa: DEFAULT_TABLE_PREFS,
};

/**
 * The factory preview thumbnail: on a phone or tablet, the small one (a modest phone cannot
 * handle dozens of 488 px images); if the person has already chosen one, theirs rules.
 */
export function defaultPreviewQuality(touch: boolean, desktop: boolean): ThumbnailWidth {
	return touch && !desktop ? 244 : DEFAULTS.calidadVista;
}

function readStored(): Preferences {
	const format = currentFormFactor();
	const factory = defaultTablePrefs(format.tactil);
	const defaults: Preferences = {
		...DEFAULTS,
		calidadVista: defaultPreviewQuality(format.tactil, format.tamano === "escritorio"),
	};
	try {
		const raw = localStorage.getItem(STORAGE_KEY);
		if (!raw) return { ...defaults, mesa: factory };
		const stored = JSON.parse(raw) as Partial<Preferences>;
		return {
			...defaults,
			...stored,
			mesa: { ...factory, ...(stored.mesa ?? {}) },
		};
	} catch {
		return { ...defaults, mesa: factory };
	}
}

function savePrefs(s: Preferences) {
	const p: Preferences = {
		lang: s.lang,
		imagePolicy: s.imagePolicy,
		addTokens: s.addTokens,
		calidadVista: s.calidadVista,
		pedirConfirmacionAlCargar: s.pedirConfirmacionAlCargar,
		zoom: s.zoom,
		infoCarta: s.infoCarta,
		actualizarSola: s.actualizarSola,
		disenarCopias: s.disenarCopias,
		tutorialesVistos: s.tutorialesVistos,
		mesa: s.mesa,
	};
	try {
		localStorage.setItem(STORAGE_KEY, JSON.stringify(p));
	} catch {
		/* no storage: this session only */
	}
}

export const useUi = create<UiStore>((set, get) => ({
	...readStored(),
	vista: "deck",
	setVista: (view) => set({ vista: view }),
	tutorial: null,
	abrirTutorial: (tutorial) => {
		const seen = get().tutorialesVistos;
		set({
			tutorial,
			...(tutorial && !seen.includes(tutorial) ? { tutorialesVistos: [...seen, tutorial] } : {}),
		});
		savePrefs(get());
	},
	disenando: null,
	disenar: (id) => {
		set({ disenando: id, ...(id ? { vista: "disenar" as const } : {}) });
	},
	verReversos: false,
	seleccion: [],
	ancla: null,
	dialogo: null,
	ultimaAccion: null,
	setZoom: (z) => {
		set({ zoom: Math.round(Math.max(ZOOM_MIN, Math.min(ZOOM_MAX, z)) * 100) / 100 });
		savePrefs(get());
	},
	setVerReversos: (showBacks) => set({ verReversos: showBacks }),
	setInfoCarta: (cardInfo) => {
		set({ infoCarta: cardInfo });
		savePrefs(get());
	},
	seleccionar: (selection, anchor) =>
		set({ seleccion: selection, ancla: anchor === undefined ? get().ancla : anchor }),
	abrir: (dialog) => set({ dialogo: dialog }),
	anunciar: (lastAction) => set({ ultimaAccion: lastAction }),
	setPreferencia: (k, v) => {
		set({ [k]: v } as Partial<UiStore>);
		savePrefs(get());
	},
	setMesa: (change) => {
		set({ mesa: { ...get().mesa, ...change } });
		savePrefs(get());
	},
}));
