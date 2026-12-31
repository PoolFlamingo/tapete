import "@/lib/storage-keys";
import { create } from "zustand";
import type { ImagePolicy } from "@/bindings/ImagePolicy";
import type { Intensity } from "@/bindings/Intensity";
import type { Pressure } from "@/bindings/Pressure";
import type { BoardLayoutConfig } from "@/features/table/board-layout";
import type { Intensity3d } from "@/features/table/depth";
import { DEFAULT_FACTORY_MAT, type FactoryMat } from "@/features/table/factory-mats";
import { currentFormFactor } from "@/lib/form-factor";
import type { ThumbnailWidth } from "@/lib/image-url";
import { readUpgraded, upgradeScreenPrefs } from "@/lib/stored-prefs";

/**
 * Screen state that does not belong to the deck: zoom, selection, open dialogs, the footer's
 * last action and the list preferences (language, image policy…), the latter remembered on
 * this computer.
 */
type Preferences = {
	lang: string;
	imagePolicy: ImagePolicy;
	addTokens: boolean;
	previewQuality: ThumbnailWidth;
	confirmOnLoad: boolean;
	zoom: number;
	cardInfo: boolean;
	/** Look for and download new versions by itself (at startup and every few hours). */
	autoUpdate: boolean;
	/** On desktop, closing the window leaves the app in the system tray. */
	closeToTray: boolean;
	/** In Design, the arrows also go through each card's copies. */
	designCopies: boolean;
	/** The screens whose tutorial has already appeared (it only appears by itself the first time). */
	seenTutorials: View[];
	/** Settings > Table. */
	table: TablePreferences;
};

/**
 * How dice and coins are painted: 3D (three.js and physics), CSS 3D (low poly, without WebGL),
 * 2D or the best the machine can handle.
 */
export type DiceLevel = "auto" | "3d" | "css" | "2d";

/** What «Play» prepares: a solo game, one of several people on this device or one online. */
export type EntryMode = "solo" | "local" | "online";

/** The game table settings (Settings > Table). */
export type TablePreferences = {
	/** Size of the battlefield cards, in % (25–200). */
	cardSize: number;
	/** Image width of the battlefield cards. */
	quality: 146 | 244 | 488;
	/** Width of the large view on hover, in px. */
	largeView: number;
	/** The status panel next to the large view. */
	statusPanel: boolean;
	reduceMotion: boolean;
	shadows: boolean;
	/** 3D effect: the dragged card lifts and tilts, and the hand has depth. */
	effect3d: boolean;
	/** How noticeable the 3D effect is (`PRESETS_3D` in `features/table/depth.ts`). */
	intensity3d: Intensity3d;
	/** The cloth the board is painted with when there is no playmat (`features/table/factory-mats.ts`). */
	factoryMat: FactoryMat;
	/** Frame counter (debugging). */
	fps: boolean;
	/** How rolls are painted. */
	dice: DiceLevel;
	/** Volume of the table sounds (0–100). */
	volume: number;
	/** Sound on rolling dice and flipping coins. */
	diceSounds: boolean;
	/** Card sounds: shuffle, draw, tap and play. */
	cardSounds: boolean;
	/** Sound on passing the turn and when it is yours. */
	turnSounds: boolean;
	/** Sound of chat messages and notices and of the sparring ghost. */
	chatSounds: boolean;
	/** In a replay, let cards and turn make sounds and show each step's dice. */
	replayEffects: boolean;
	/** The sparring intensity solo play starts with. */
	sparring: Intensity;
	/** Whether the sparring «How it works» card has already been shown. */
	sparringSeen: boolean;
	/** Holding the left button opens the card menu. */
	holdToOpenMenu: boolean;
	/** When attaching an aura or equipment with a fixed «+N/+N», offer to add it. */
	offerBonus: boolean;
	/** The ghost's life in solo play. */
	ghost: boolean;
	/** How many imagined opponents a solo game starts with. */
	ghostOpponents: number;
	/** The last choice of «Ghosts that fight» in a solo game (`Variants.ghosts`); off by default. */
	ghostsFight: boolean;
	/** How strong the ghosts that fight are (`GhostRules.pressure`). */
	ghostPressure: Pressure;
	/** With several ghosts that fight, whether they take life off each other. */
	ghostsHurt: boolean;
	/** The ghosts' side of the table, folded: only their life is seen. */
	ghostsFolded: boolean;
	/** Say for a moment what the ghosts that fight have done in their turn. */
	ghostsNotice: boolean;
	/** Online: send the cursor and the dragged card, and see the others'. */
	liveMovement: boolean;
	/** On a phone, switch to watching the player whose turn it is («Focus the active player»). */
	followTurnLocal: boolean;
	/** On desktop, switch to watching the player whose turn it is (off by default). */
	followTurnDesktop: boolean;
	/** The table's top bar, hidden (a tab remains to bring it back). */
	barHidden: boolean;
	/** With several players, the roulette that shows who got to start. */
	startingRoulette: boolean;
	/** The «Wait!» button that appears when another player casts or puts an ability on the stack. */
	waitButton: boolean;
	/** The last mode chosen in «Play» (`features/table/entry-mode.tsx`). */
	entryMode: EntryMode;
	/** The last choice of «Phases» (a step indicator) when creating a game; the game fixes it. */
	phases: boolean;
	/** The last choice of «Combat assistance» when creating a game (`Variants.combat`); off by default. */
	combat: boolean;
	/** The last choice of «Share commander tax» when creating a game (`Variants.sharedTax`); off by default. */
	sharedTax: boolean;
	/** The last choice of «Play with unidentified cards» when creating a game; off by default. */
	unidentified: boolean;
	/** The last choice of «Draw at the start of the turn» when creating a game (`Assists.drawAtStart`). */
	drawAtStart: boolean;
	/** The player counters shown next to the life total. */
	trackers: string[];
	/** How the boards are laid out, remembered by number of players. */
	boardLayouts: Record<number, BoardLayoutConfig>;
	/** Hand-written card counters that are not in the catalogue (latest first). */
	customCounters: string[];
	/** Favourite card counters (from the catalogue or custom), at the top of «Add counter». */
	favoriteCounters: string[];
	/** The width, in px, of each token in «Create token» (it can be enlarged to read them). */
	tokenSize: number;
	/** How one's own hand is ordered on screen (`hand-order.ts`): by hand or by a criterion. */
	handSort: HandSort;
};

/** How the hand is ordered: as it is dragged («manual») or always by a criterion. */
export type HandSort = "manual" | "cost" | "type" | "colour" | "name";

export const DEFAULT_TABLE_PREFS: TablePreferences = {
	cardSize: 100,
	quality: 244,
	largeView: 320,
	statusPanel: true,
	reduceMotion: false,
	shadows: true,
	effect3d: true,
	intensity3d: "medium",
	factoryMat: DEFAULT_FACTORY_MAT,
	fps: false,
	dice: "auto",
	volume: 60,
	diceSounds: true,
	cardSounds: true,
	turnSounds: true,
	chatSounds: true,
	replayEffects: true,
	sparring: "off",
	sparringSeen: false,
	holdToOpenMenu: false,
	offerBonus: true,
	ghost: true,
	ghostOpponents: 1,
	ghostsFight: false,
	ghostPressure: "realistic",
	ghostsHurt: true,
	ghostsFolded: false,
	ghostsNotice: true,
	liveMovement: true,
	followTurnLocal: true,
	followTurnDesktop: false,
	barHidden: false,
	startingRoulette: true,
	waitButton: true,
	entryMode: "solo",
	phases: false,
	combat: false,
	sharedTax: false,
	unidentified: false,
	drawAtStart: true,
	trackers: [],
	boardLayouts: {},
	customCounters: [],
	favoriteCounters: [],
	tokenSize: 100,
	handSort: "manual",
};

/**
 * The table's factory settings, depending on whether it is played with a finger. With a finger
 * (tablet and phone) shadows are off and dice are in CSS 3D, which hold up on more modest
 * devices than 3D with physics; image quality stays at 244 (mobile plan, M3.9). They are only
 * the starting point: what the person has saved rules.
 */
export function defaultTablePrefs(touch: boolean): TablePreferences {
	return touch ? { ...DEFAULT_TABLE_PREFS, shadows: false, dice: "css" } : DEFAULT_TABLE_PREFS;
}

/** The dialogs opened from the cards or the bars. */
export type DialogName =
	| { kind: "edit"; id: string }
	| { kind: "variant"; id: string }
	| { kind: "link"; id: string }
	/** Batch review: of the cards `ids` or, without them, of the whole deck. */
	/** `ids`: the selection, if there is one; `soloSeleccion`: start limited to it
	 *  (it can be changed to the whole deck in the dialog). */
	| { kind: "batchLink"; ids?: string[]; selectionOnly?: boolean }
	/** `en`: position where it goes in; `hueco`: blank slot the card replaces. */
	| { kind: "add"; at?: number; slot?: string; change?: string }
	| { kind: "moveTo"; ids: string[] }
	/** The sheet of an unlinked card (`id`) or, without it, a new one: at position `at` or in the
	 *  blank slot `slot`. `design`: on to designing it when it is saved. */
	| { kind: "ownCard"; id?: string; at?: number; slot?: string; design?: boolean }
	/** Which experimental cards are already out. */
	| { kind: "released" }
	| { kind: "tokens" }
	| { kind: "sets" }
	| { kind: "stats" }
	/** Card editor: collections; fonts, packs and symbols; crop art. */
	| { kind: "collections" }
	| { kind: "designResources" }
	| { kind: "designDeck" }
	| { kind: "exportPng" };

export type View = "deck" | "library" | "search" | "design" | "table";

type UiStore = Preferences & {
	view: View;
	/** The open tutorial (a screen's), if there is one. */
	tutorial: View | null;
	/** Opens a screen's tutorial (and records it as seen) or closes it. */
	openTutorial: (v: View | null) => void;
	setView: (v: View) => void;
	/** The card being designed (a copy's id) in the «Design» view. */
	designing: string | null;
	design: (id: string | null) => void;
	showBacks: boolean;
	selection: string[];
	/** Last card clicked, to select a range with Shift. */
	anchor: string | null;
	dialog: DialogName | null;
	/** The last thing that happened, for the footer («PDF saved (6 pages)»). */
	lastAction: string | null;
	setZoom: (z: number) => void;
	setShowBacks: (b: boolean) => void;
	setCardInfo: (b: boolean) => void;
	/** Turns the editor on or off; turning it off leaves «Design» and its dialogs. */
	select: (ids: string[], anchor?: string | null) => void;
	open: (d: DialogName | null) => void;
	announce: (text: string | null) => void;
	setPreference: <K extends keyof Preferences>(k: K, v: Preferences[K]) => void;
	setTableSettings: (change: Partial<TablePreferences>) => void;
};

const STORAGE_KEY = "tapete.preferencias";

export const ZOOM_MIN = 0.4;
export const ZOOM_MAX = 2.5;

const DEFAULTS: Preferences = {
	lang: "en",
	imagePolicy: "withImage",
	addTokens: false,
	previewQuality: 488,
	confirmOnLoad: true,
	zoom: 0.8,
	cardInfo: false,
	autoUpdate: true,
	closeToTray: true,
	designCopies: false,
	seenTutorials: [],
	table: DEFAULT_TABLE_PREFS,
};

/**
 * The factory preview thumbnail: on a phone or tablet, the small one (a modest phone cannot
 * handle dozens of 488 px images); if the person has already chosen one, theirs rules.
 */
export function defaultPreviewQuality(touch: boolean, desktop: boolean): ThumbnailWidth {
	return touch && !desktop ? 244 : DEFAULTS.previewQuality;
}

function readStored(): Preferences {
	const format = currentFormFactor();
	const factory = defaultTablePrefs(format.touch);
	const defaults: Preferences = {
		...DEFAULTS,
		previewQuality: defaultPreviewQuality(format.touch, format.size === "desktop"),
	};
	try {
		const saved = readUpgraded(STORAGE_KEY, upgradeScreenPrefs);
		if (!saved) return { ...defaults, table: factory };
		const stored = saved as Partial<Preferences>;
		return {
			...defaults,
			...stored,
			table: { ...factory, ...(stored.table ?? {}) },
		};
	} catch {
		return { ...defaults, table: factory };
	}
}

function savePrefs(s: Preferences) {
	const p: Preferences = {
		lang: s.lang,
		imagePolicy: s.imagePolicy,
		addTokens: s.addTokens,
		previewQuality: s.previewQuality,
		confirmOnLoad: s.confirmOnLoad,
		zoom: s.zoom,
		cardInfo: s.cardInfo,
		autoUpdate: s.autoUpdate,
		closeToTray: s.closeToTray,
		designCopies: s.designCopies,
		seenTutorials: s.seenTutorials,
		table: s.table,
	};
	try {
		localStorage.setItem(STORAGE_KEY, JSON.stringify(p));
	} catch {
		/* no storage: this session only */
	}
}

export const useUi = create<UiStore>((set, get) => ({
	...readStored(),
	// The app opens on the library (the deck of last time is still opened in the background).
	view: "library",
	setView: (view) => set({ view: view }),
	tutorial: null,
	openTutorial: (tutorial) => {
		const seen = get().seenTutorials;
		set({
			tutorial,
			...(tutorial && !seen.includes(tutorial) ? { seenTutorials: [...seen, tutorial] } : {}),
		});
		savePrefs(get());
	},
	designing: null,
	design: (id) => {
		set({ designing: id, ...(id ? { view: "design" as const } : {}) });
	},
	showBacks: false,
	selection: [],
	anchor: null,
	dialog: null,
	lastAction: null,
	setZoom: (z) => {
		set({ zoom: Math.round(Math.max(ZOOM_MIN, Math.min(ZOOM_MAX, z)) * 100) / 100 });
		savePrefs(get());
	},
	setShowBacks: (showBacks) => set({ showBacks: showBacks }),
	setCardInfo: (cardInfo) => {
		set({ cardInfo: cardInfo });
		savePrefs(get());
	},
	select: (selection, anchor) =>
		set({ selection: selection, anchor: anchor === undefined ? get().anchor : anchor }),
	open: (dialog) => set({ dialog: dialog }),
	announce: (lastAction) => set({ lastAction: lastAction }),
	setPreference: (k, v) => {
		set({ [k]: v } as Partial<UiStore>);
		savePrefs(get());
	},
	setTableSettings: (change) => {
		set({ table: { ...get().table, ...change } });
		savePrefs(get());
	},
}));
