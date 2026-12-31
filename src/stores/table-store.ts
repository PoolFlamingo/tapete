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
import { standaloneTranslation } from "@/components/language-provider";
import { announce, announceCards, arrivedInHand, untappedIn } from "@/features/table/effects";
import { withCreatureName } from "@/features/table/ghosts/creatures";
import { resetLifeHistory } from "@/features/table/life-history";
import { useReplay } from "@/stores/replay-store";
import { useOriginals, withOriginals } from "./originals-store";

/**
 * **The table on screen.** It keeps the view Rust sends (`table_engine::view`) normalised —cards, zones
 * and players by key— and applies the patches as they arrive, without recalculating anything:
 * Rust decides what is seen. If a patch does not follow the previous one (`version`), the whole
 * view is requested.
 *
 * Separately, what belongs only to the screen (selection, card under the mouse, log of what is
 * happening), which never travels to Rust.
 */

/** A zone's key in the store. */
export function zoneKey(z: ZoneRef): string {
	return z.type === "owned" ? `${z.player}:${z.zone}` : `c:${z.zone}`;
}

export type Table = {
	version: number;
	me: PlayerId | null;
	format: Format | null;
	variants: Variants | null;
	options: Options | null;
	cards: Record<number, CardView>;
	zones: Record<string, ZoneView>;
	players: Record<number, PlayerView>;
	/** The seat order. */
	seats: PlayerId[];
	general: GeneralView | null;
};

export const EMPTY_TABLE: Table = {
	version: -1,
	me: null,
	format: null,
	variants: null,
	options: null,
	cards: {},
	zones: {},
	players: {},
	seats: [],
	general: null,
};

/** A card as this screen shows it: its original, or the name of a ghost's creature translated. */
const seen = (c: CardView, originals: Parameters<typeof withOriginals>[1]): CardView =>
	withCreatureName(withOriginals(c, originals), standaloneTranslation);

/** The whole table from a view. */
export function fromView(v: TableView): Table {
	const cards: Record<number, CardView> = {};
	const originals = useOriginals.getState();
	for (const c of v.cards) cards[c.id] = seen(c, originals);
	const zones: Record<string, ZoneView> = {};
	for (const z of v.zones) zones[zoneKey(z.zone)] = z;
	const players: Record<number, PlayerView> = {};
	for (const j of v.players) players[j.id] = j;
	return {
		version: v.version,
		me: v.me,
		format: v.format,
		variants: v.variants,
		options: v.options,
		cards: cards,
		zones: zones,
		players: players,
		seats: v.players.map((j) => j.id),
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
	let cards = m.cards;
	if (p.cards.length > 0 || p.removed.length > 0) {
		cards = { ...m.cards };
		for (const id of p.removed) delete cards[id];
		const originals = useOriginals.getState();
		for (const c of p.cards) cards[c.id] = seen(c, originals);
	}
	let zones = m.zones;
	if (p.zones.length > 0) {
		zones = { ...m.zones };
		for (const z of p.zones) zones[zoneKey(z.zone)] = z;
	}
	let players = m.players;
	if (p.players.length > 0) {
		players = { ...m.players };
		for (const j of p.players) players[j.id] = j;
	}
	return {
		...m,
		version: p.version,
		cards: cards,
		zones: zones,
		players: players,
		general: p.general ?? m.general,
	};
}

/** What is recorded of each event for the log (the latest ones). */
export const MAX_LOG = 500;

type TableStore = Table & {
	/** There is an open game and the screen is subscribed. */
	isActive: boolean;
	/** The latest events, for the log. */
	log: Event[];
	/** Card selection on screen. */
	selection: CardId[];
	/** The card under the mouse (large view). */
	over: CardId | null;
	/** The card being inspected (detail with its text). */
	inspection: CardId | null;
	/**
	 * Whose board is shown (`null`: one's own). Online, to look at an opponent's; simultaneous
	 * boards come with Phase G.
	 */
	watching: PlayerId | null;
	/**
	 * The whole view. With `log` (on subscribing, undoing or restarting) the log changes too:
	 * what was undone and what came before no longer shows.
	 */
	receiveView: (v: TableView, log?: Event[]) => void;
	/** Applies a patch; returns `false` if the view has to be requested. */
	receivePatch: (p: ViewPatch, ev: Event) => boolean;
	close: () => void;
	select: (ids: CardId[]) => void;
	toggle: (id: CardId) => void;
	setOver: (id: CardId | null) => void;
	inspect: (id: CardId | null) => void;
	look: (j: PlayerId | null) => void;
	/** Updates the card faces with the «originals» mode (E9). */
	reapplyOriginals: () => void;
};

export const useTable = create<TableStore>((set, get) => ({
	...EMPTY_TABLE,
	isActive: false,
	log: [],
	selection: [],
	over: null,
	inspection: null,
	watching: null,
	receiveView: (v, log) => {
		const m = fromView(v);
		// A full view (reconnecting, undoing, another game): the life history starts from here.
		resetLifeHistory(m.general?.turn.number ?? null);
		set({
			...(log ? { log: log.slice(-MAX_LOG) } : {}),
			...m,
			isActive: true,
			selection: get().selection.filter((id) => id in m.cards),
			// Another game (or undo) reuses ids: whatever is under the mouse is no longer valid.
			over: !log && m.cards[get().over ?? -1] ? get().over : null,
		});
	},
	receivePatch: (p, ev) => {
		const m = withPatch(get(), p);
		if (!m) return false;
		const log = [...get().log, ev];
		if (log.length > MAX_LOG) log.splice(0, log.length - MAX_LOG);
		const removed = new Set(p.removed);
		const before = get();
		set({
			...m,
			log: log,
			selection: get().selection.filter((id) => !removed.has(id)),
			over: get().over !== null && removed.has(get().over as number) ? null : get().over,
		});
		// Screen-only effects (the life pill…): only patches announce, never a full view.
		// With a replay being watched nothing is announced either (it jumps and plays back by itself).
		if (!useReplay.getState().isActive) {
			const turn = get().general?.turn.active ?? null;
			const who = ev.actor.type === "player" ? ev.actor.id : turn;
			announce(before, get(), ev, {
				turnPlayer: turn,
				turn: get().general?.turn.number ?? null,
				drawn: who === null ? [] : arrivedInHand(who, before.cards, p.cards),
				untapped: untappedIn(before.cards, p.cards),
			});
			announceCards(
				before,
				get(),
				p.cards.map((c) => c.id),
				p.removed,
				ev,
			);
		}
		return true;
	},
	close: () => {
		useOriginals.getState().clear();
		set({
			...EMPTY_TABLE,
			isActive: false,
			log: [],
			selection: [],
			over: null,
			inspection: null,
			watching: null,
		});
	},
	select: (selection) => set({ selection: selection }),
	toggle: (id) => {
		const s = get().selection;
		set({ selection: s.includes(id) ? s.filter((x) => x !== id) : [...s, id] });
	},
	setOver: (hovered) => set({ over: hovered }),
	inspect: (inspection) => set({ inspection: inspection }),
	look: (j) => set({ watching: j === get().me ? null : j, selection: [] }),
	reapplyOriginals: () => {
		const originals = useOriginals.getState();
		const cards = get().cards;
		let fresh: Record<number, CardView> | null = null;
		for (const c of Object.values(cards)) {
			const n = withOriginals(c, originals);
			if (n !== c) {
				fresh ??= { ...cards };
				fresh[c.id] = n;
			}
		}
		if (fresh) set({ cards: fresh });
	},
}));

/** Whose board is shown: the one being looked at or one's own. */
export function boardOf(m: Pick<TableStore, "watching" | "me">): PlayerId {
	return m.watching ?? m.me ?? 0;
}

/** An empty array that is always the same one (selectors must not create a new one). */
export const NONE: never[] = [];

/** A zone's cards, in order (those that are visible). */
export function cardsIn(m: Pick<Table, "zones">, z: ZoneRef): CardId[] {
	return m.zones[zoneKey(z)]?.cards ?? NONE;
}

/** How many cards there are in a zone (visible or not). */
export function countIn(m: Pick<Table, "zones">, z: ZoneRef): number {
	return m.zones[zoneKey(z)]?.count ?? 0;
}
