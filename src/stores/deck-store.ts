import { create } from "zustand";
import type { Deck } from "@/bindings/Deck";
import type { DeckCard } from "@/bindings/DeckCard";
import type { PrintSettings } from "@/bindings/PrintSettings";
import { call } from "@/lib/ipc";

/**
 * **The open deck.** A single store for the deck screen: the cards, the print settings, the
 * undo history and the autosave state.
 *
 * 🛑 Every change goes through `aplicar()`, which records the previous state in the history
 * and marks the deck as pending save. Saving is done by `startAutosave()` (800 ms after the
 * last change, one in flight at a time), so no screen calls `deck_save` on its own.
 */

export type SaveState = "saved" | "saving" | "dirty" | "error";

/** What gets undone: cards, settings and back (not the list text). */
type Snapshot = Pick<Deck, "cards" | "settings" | "defaultBack">;

const MAX_HISTORY = 100;

type DeckStore = {
	deck: Deck | null;
	guardado: SaveState;
	errorGuardado: unknown;
	/** A version that grows with every change (the autosave compares it). */
	version: number;
	pasado: Snapshot[];
	futuro: Snapshot[];

	cargar: (deck: Deck) => void;
	aplicar: (change: (d: Deck) => Partial<Deck>) => void;
	setCartas: (f: (c: DeckCard[]) => DeckCard[]) => void;
	setAjustes: (f: (s: PrintSettings) => PrintSettings) => void;
	/** Changes that are not undone (name, list text). */
	setSinHistorial: (change: Partial<Pick<Deck, "name" | "decklistText">>) => void;
	/**
	 * Changes cards without recording it in the history: for what is not a user change (redone
	 * design thumbnails). It only touches the cards that are still the same object as `antes` (if
	 * the user changed them meanwhile, their change wins).
	 */
	refrescarCartas: (before: DeckCard[], fresh: DeckCard[]) => void;
	deshacer: () => void;
	rehacer: () => void;
	_marcarGuardado: (state: SaveState, error?: unknown) => void;
};

const snapshot = (d: Deck): Snapshot => ({
	cards: d.cards,
	settings: d.settings,
	defaultBack: d.defaultBack,
});

export const useDeck = create<DeckStore>((set, get) => ({
	deck: null,
	guardado: "saved",
	errorGuardado: null,
	version: 0,
	pasado: [],
	futuro: [],

	cargar: (deck) =>
		set({ deck, guardado: "saved", errorGuardado: null, pasado: [], futuro: [], version: 0 }),

	aplicar: (change) => {
		const { deck, pasado: past, version } = get();
		if (!deck) return;
		const patch = change(deck);
		set({
			deck: { ...deck, ...patch },
			pasado: [...past, snapshot(deck)].slice(-MAX_HISTORY),
			futuro: [],
			guardado: "dirty",
			version: version + 1,
		});
	},

	setCartas: (f) => get().aplicar((d) => ({ cards: f(d.cards) })),
	setAjustes: (f) => get().aplicar((d) => ({ settings: f(d.settings) })),

	setSinHistorial: (change) => {
		const { deck, version } = get();
		if (!deck) return;
		set({ deck: { ...deck, ...change }, guardado: "dirty", version: version + 1 });
	},

	refrescarCartas: (before, fresh) => {
		const { deck, version } = get();
		if (!deck || fresh.length === 0) return;
		const previousById = new Map(before.map((c) => [c.id, c]));
		const byId = new Map(fresh.map((c) => [c.id, c]));
		let changedCount = 0;
		const cards = deck.cards.map((c) => {
			const n = byId.get(c.id);
			if (!n || previousById.get(c.id) !== c) return c;
			changedCount++;
			return n;
		});
		if (changedCount === 0) return;
		set({ deck: { ...deck, cards }, guardado: "dirty", version: version + 1 });
	},

	deshacer: () => {
		const { deck, pasado: past, futuro: future, version } = get();
		const previous = past.at(-1);
		if (!deck || !previous) return;
		set({
			deck: { ...deck, ...previous },
			pasado: past.slice(0, -1),
			futuro: [snapshot(deck), ...future],
			guardado: "dirty",
			version: version + 1,
		});
	},

	rehacer: () => {
		const { deck, pasado: past, futuro: future, version } = get();
		const nextNumber = future[0];
		if (!deck || !nextNumber) return;
		set({
			deck: { ...deck, ...nextNumber },
			pasado: [...past, snapshot(deck)],
			futuro: future.slice(1),
			guardado: "dirty",
			version: version + 1,
		});
	},

	_marcarGuardado: (saved, error) => set({ guardado: saved, errorGuardado: error ?? null }),
}));

/**
 * Saves the deck 800 ms after the last change. A single save in flight: if another change
 * arrives while saving, when it finishes the next one is chained with the latest version.
 * Returns the function that stops it.
 */
export function startAutosave(delayMs = 800): () => void {
	let timer: ReturnType<typeof setTimeout> | null = null;
	let inFlight = false;
	let pending = false;

	const save = async () => {
		const { deck, version, _marcarGuardado: _markSaved } = useDeck.getState();
		if (!deck) return;
		if (inFlight) {
			pending = true;
			return;
		}
		// Rust is rewriting this deck: wait for it to give it back (and if it was reloaded on
		// return, there is nothing left to save).
		if (loan?.id === deck.id) {
			schedule();
			return;
		}
		if (useDeck.getState().guardado === "saved") return;
		inFlight = true;
		_markSaved("saving");
		let finished = () => {};
		saveInFlight = new Promise<void>((r) => {
			finished = r;
		});
		try {
			await call("deck_save", { deck });
			// If there were changes while saving, it stays dirty.
			_markSaved(useDeck.getState().version === version ? "saved" : "dirty");
		} catch (e) {
			_markSaved("error", e);
		} finally {
			inFlight = false;
			finished();
			saveInFlight = null;
			if (pending || useDeck.getState().guardado === "dirty") {
				pending = false;
				schedule();
			}
		}
	};

	const schedule = () => {
		if (timer) clearTimeout(timer);
		timer = setTimeout(() => {
			timer = null;
			void save();
		}, delayMs);
	};

	const stop = useDeck.subscribe((s, before) => {
		if (s.version !== before.version && s.guardado === "dirty") schedule();
	});

	return () => {
		stop();
		if (timer) clearTimeout(timer);
	};
}

/**
 * Opens the last used deck or, if there is none (or it no longer exists), creates a new one.
 */
export async function openInitialDeck(newName: string): Promise<Deck> {
	const last = await call("app_setting_get", { key: "last_deck_id" });
	let deck: Deck | null = null;
	if (last) {
		try {
			deck = await call("deck_open", { id: last });
		} catch {
			deck = null;
		}
	}
	if (!deck) deck = await call("deck_create", { name: newName });
	await call("app_setting_set", { key: "last_deck_id", value: deck.id });
	useDeck.getState().cargar(deck);
	return deck;
}

/** Saves right now whatever is pending (before switching decks). */
export async function saveNow(): Promise<void> {
	const { deck, guardado: saved, version, _marcarGuardado: _markSaved } = useDeck.getState();
	if (!deck || saved === "saved") return;
	if (loan?.id === deck.id) {
		// While Rust replaces it, what is on screen is no longer valid; while it completes its
		// images, it is saved merged with what it already downloaded.
		if (!loan.conservar) return;
		const inRust = await call("deck_open", { id: deck.id });
		const current = useDeck.getState().deck ?? deck;
		await call("deck_save", {
			deck: { ...current, cards: mergeCards(loan.cartas, current.cards, inRust.cards) },
		});
		return;
	}
	await call("deck_save", { deck });
	if (useDeck.getState().version === version) _markSaved("saved");
}

/**
 * **Lending the open deck to Rust.** When Rust writes a deck with its id into the database
 * (replacing it on import or on receiving another version, completing missing images), the
 * screen's autosave would overwrite it with the old copy. While the loan lasts nothing from the
 * screen is saved.
 */
type Loan = {
	id: string;
	/** Complete: what the person changes meanwhile is kept. */
	conservar: boolean;
	/** The cards at the start: the ones still being the same object have not been touched. */
	cartas: DeckCard[];
	version: number;
	veces: number;
};
let loan: Loan | null = null;
let saveInFlight: Promise<void> | null = null;
/** The return of the last loan (re-reading the deck), while it lasts. */
let returning: Promise<void> | null = null;

/** What the loan returns: re-reads the deck from Rust. */
export type ReturnDeck = () => Promise<void>;

/**
 * The cards after a loan with `conservar`: Rust's for those the person did not touch (still
 * the same object as `antes`), theirs for the rest.
 */
export function mergeCards(
	before: DeckCard[],
	currentCards: DeckCard[],
	fromRust: DeckCard[],
): DeckCard[] {
	const previousById = new Map(before.map((c) => [c.id, c]));
	const byId = new Map(fromRust.map((c) => [c.id, c]));
	return currentCards.map((c) => {
		const r = byId.get(c.id);
		return r && previousById.get(c.id) === c ? r : c;
	});
}

/**
 * Before Rust writes deck `id`: if it is the open one, saves what is pending, stops the
 * autosave and returns the function that, when done (well or badly), re-reads it from Rust. If
 * it is not the open one, `null`. `conservar: false` (replace) discards what is on screen and
 * loads Rust's without history; `true` (complete) merges with `mergeCards`.
 */
export async function lendDeck(
	id: string,
	{ conservar: keep }: { conservar: boolean },
): Promise<ReturnDeck | null> {
	while (returning) await returning;
	if (useDeck.getState().deck?.id !== id) return null;
	if (saveInFlight) await saveInFlight;
	if (loan?.id === id && loan.veces > 0) {
		loan.veces += 1;
		loan.conservar &&= keep;
	} else {
		await saveNow();
		const s = useDeck.getState();
		if (s.deck?.id !== id) return null;
		loan = { id, conservar: keep, cartas: s.deck.cards, version: s.version, veces: 1 };
	}
	const p = loan;
	let returned = false;
	return async () => {
		if (returned || loan !== p) return;
		returned = true;
		p.veces -= 1;
		if (p.veces > 0) return;
		const returnJob = (async () => {
			try {
				if (useDeck.getState().deck?.id !== id) return;
				const inRust = await call("deck_open", { id });
				const now = useDeck.getState();
				if (now.deck?.id !== id) return;
				if (!p.conservar || now.version === p.version) now.cargar(inRust);
				else now.refrescarCartas(p.cartas, inRust.cards);
			} catch {
				// If it no longer exists or cannot be read, what is on screen stays.
			} finally {
				loan = null;
			}
		})();
		returning = returnJob;
		await returnJob;
		if (returning === returnJob) returning = null;
	};
}

/** Opens another deck from the library (saving the current one first). */
export async function openDeck(id: string): Promise<Deck> {
	await saveNow();
	const deck = await call("deck_open", { id });
	await call("app_setting_set", { key: "last_deck_id", value: deck.id });
	useDeck.getState().cargar(deck);
	return deck;
}
