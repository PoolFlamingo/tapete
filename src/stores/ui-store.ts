import { create } from "zustand";
import type { ImagePolicy } from "@/bindings/ImagePolicy";
import type { Intensity } from "@/bindings/Intensity";
import type { BoardLayoutConfig } from "@/features/table/board-layout";
import type { Intensity3d } from "@/features/table/depth";
import { currentFormFactor } from "@/lib/form-factor";
import type { ThumbnailWidth } from "@/lib/image-url";

/**
 * Estado de pantalla que no es del deck: zoom, selección, diálogos abiertos,
 * la última acción del pie y las preferencias de la lista (idioma, política
 * de imagen…), estas últimas recordadas en este equipo.
 */
type Preferences = {
	lang: string;
	imagePolicy: ImagePolicy;
	addTokens: boolean;
	calidadVista: ThumbnailWidth;
	pedirConfirmacionAlCargar: boolean;
	zoom: number;
	infoCarta: boolean;
	/** Buscar y bajar las versiones nuevas sola (al arrancar y cada pocas horas). */
	actualizarSola: boolean;
	/** En Diseñar, las flechas pasan también por las copias de cada carta. */
	disenarCopias: boolean;
	/** Las pantallas cuyo tutorial ya ha salido (solo sale solo la primera vez). */
	tutorialesVistos: View[];
	/** Ajustes > Mesa. */
	mesa: TablePreferences;
};

/**
 * Cómo se pintan los dados y las monedas: 3D (three.js y física), CSS 3D
 * (low poly, sin WebGL), 2D o lo mejor que aguante el equipo.
 */
export type DiceLevel = "auto" | "3d" | "css" | "2d";

/** Los ajustes de la mesa de juego (Ajustes > Mesa). */
export type TablePreferences = {
	/** Tamaño de las cartas del campo, en % (25–200). */
	tamanoCartas: number;
	/** Ancho de la imagen de las cartas del campo. */
	calidad: 146 | 244 | 488;
	/** Ancho de la vista grande al pasar el ratón, en px. */
	vistaGrande: number;
	/** El panel de estado junto a la vista grande. */
	panelEstado: boolean;
	reducirAnimaciones: boolean;
	sombras: boolean;
	/** Efecto 3D: la carta arrastrada se levanta e inclina, y la mano tiene profundidad. */
	efecto3d: boolean;
	/** Cuánto se nota el efecto 3D (`PRESETS_3D` de `mesa/profundidad.ts`). */
	intensidad3d: Intensity3d;
	/** Contador de fotogramas (depuración). */
	fps: boolean;
	/** Cómo se pintan las tiradas. */
	dados: DiceLevel;
	/** Volumen de los sonidos de la mesa (0–100). */
	volumen: number;
	/** Sonido al tirar dados y lanzar monedas. */
	sonidoDados: boolean;
	/** Sonido de las cartas: barajar, robar, girar y jugar. */
	sonidoCartas: boolean;
	/** Sonido al pasar el turno y cuando es el tuyo. */
	sonidoTurno: boolean;
	/** Sonido de los mensajes y avisos del chat y del fantasma del sparring. */
	sonidoChat: boolean;
	/** En una repetición, que suenen las cartas y el turno y se vean los dados de cada paso. */
	efectosRepeticion: boolean;
	/** La intensidad del sparring con la que empieza el solitario. */
	sparring: Intensity;
	/** Si ya se enseñó la tarjeta de «Cómo funciona» del sparring. */
	sparringVisto: boolean;
	/** Mantener pulsado el botón izquierdo abre el menú de la carta. */
	clicSostenido: boolean;
	/** Al adjuntar un aura o equipo con un «+N/+N» fijo, ofrecer sumarlo. */
	ofrecerBono: boolean;
	/** La vida del fantasma en solitario. */
	fantasma: boolean;
	/** Con cuántos rivales imaginados empieza un solitario. */
	rivalesFantasma: number;
	/** En red: mandar el cursor y la carta que se arrastra, y ver los de los demás. */
	movimientoEnVivo: boolean;
	/** En el móvil, pasar a mirar al jugador del turno («Enfocar al jugador activo»). */
	seguirTurnoLocal: boolean;
	/** En escritorio, pasar a mirar al jugador del turno (de fábrica, apagado). */
	seguirTurnoEscritorio: boolean;
	/** La barra de arriba de la mesa, escondida (queda una pestaña para sacarla). */
	barraOculta: boolean;
	/** Con varios jugadores, la ruleta que enseña a quién le ha tocado empezar. */
	ruletaEmpieza: boolean;
	/** Los contadores de jugador que se enseñan junto a la vida. */
	trackers: string[];
	/** Cómo se reparten los tableros, recordado por número de jugadores. */
	disposicion: Record<number, BoardLayoutConfig>;
	/** Los contadores de carta escritos a mano que no son del catálogo (el último, primero). */
	contadoresPropios: string[];
	/** Los contadores de carta favoritos (del catálogo o propios), arriba en «Añadir contador». */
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
 * Lo de fábrica de la mesa, según se juegue con el dedo o no. Con el dedo
 * (tableta y móvil) van las sombras apagadas y los dados en CSS 3D, que
 * aguantan en equipos más modestos que el 3D con física; la calidad de
 * imagen sigue en 244 (plan del móvil, M3.9). Solo son el punto de partida:
 * lo que la persona haya guardado manda.
 */
export function defaultTablePrefs(touch: boolean): TablePreferences {
	return touch ? { ...DEFAULT_TABLE_PREFS, sombras: false, dados: "css" } : DEFAULT_TABLE_PREFS;
}

/** Los diálogos que se abren desde las cartas o las barras. */
export type DialogName =
	| { tipo: "editar"; id: string }
	| { tipo: "variante"; id: string }
	| { tipo: "vincular"; id: string }
	/** Revisión en bloque: de las cartas `ids` o, sin ellas, de todo el deck. */
	/** `ids`: la selección, si la hay; `soloSeleccion`: empezar limitado a ella
	 *  (se puede cambiar a todo el deck en el diálogo). */
	| { tipo: "vincularLote"; ids?: string[]; soloSeleccion?: boolean }
	/** `en`: posición donde entra; `hueco`: casilla en blanco que la carta sustituye. */
	| { tipo: "anadir"; en?: number; hueco?: string; cambiar?: string }
	| { tipo: "moverA"; ids: string[] }
	| { tipo: "fichas" }
	| { tipo: "sets" }
	| { tipo: "estadisticas" }
	/** Editor de cartas: colecciones; letras, packs y símbolos; recortar arte. */
	| { tipo: "colecciones" }
	| { tipo: "recursosDiseno" }
	| { tipo: "disenarDeck" }
	| { tipo: "exportarPng" };

export type View = "deck" | "biblioteca" | "buscar" | "disenar" | "mesa";

type UiStore = Preferences & {
	vista: View;
	/** El tutorial abierto (el de una pantalla), si lo hay. */
	tutorial: View | null;
	/** Abre el tutorial de una pantalla (y lo apunta como visto) o lo cierra. */
	abrirTutorial: (v: View | null) => void;
	setVista: (v: View) => void;
	/** La carta que se está diseñando (id de una copia) en la vista «Diseñar». */
	disenando: string | null;
	disenar: (id: string | null) => void;
	verReversos: boolean;
	seleccion: string[];
	/** Última carta pulsada, para seleccionar un tramo con Mayús. */
	ancla: string | null;
	dialogo: DialogName | null;
	/** Lo último que ha pasado, para el pie («PDF guardado (6 páginas)»). */
	ultimaAccion: string | null;
	setZoom: (z: number) => void;
	setVerReversos: (b: boolean) => void;
	setInfoCarta: (b: boolean) => void;
	/** Enciende o apaga el editor; al apagarlo se sale de «Diseñar» y de sus diálogos. */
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
 * La miniatura de la vista previa de fábrica: en un móvil o una tableta, la
 * pequeña (un teléfono modesto no aguanta decenas de imágenes de 488 px); si
 * la persona ya eligió una, manda la suya.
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
		/* sin almacenamiento: solo esta sesión */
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
