import { create } from "zustand";
import type { Deck } from "@/bindings/Deck";
import type { DeckCard } from "@/bindings/DeckCard";
import type { PrintSettings } from "@/bindings/PrintSettings";
import { call } from "@/lib/ipc";

/**
 * **El deck abierto.** Un solo store para la pantalla del deck: las cartas,
 * los ajustes de impresión, el historial para deshacer y el estado del
 * autoguardado.
 *
 * 🛑 Todo cambio pasa por `aplicar()`, que apunta el estado anterior en el
 * historial y marca el deck como pendiente de guardar. El guardado lo hace
 * `iniciarAutoguardado()` (800 ms después del último cambio, uno en vuelo
 * cada vez), así que ninguna pantalla llama a `deck_save` por su cuenta.
 */

export type SaveState = "saved" | "saving" | "dirty" | "error";

/** Lo que se deshace: cartas, ajustes y reverso (no el texto de la lista). */
type Snapshot = Pick<Deck, "cards" | "settings" | "defaultBack">;

const MAX_HISTORY = 100;

type DeckStore = {
	deck: Deck | null;
	guardado: SaveState;
	errorGuardado: unknown;
	/** Versión que crece con cada cambio (el autoguardado la compara). */
	version: number;
	pasado: Snapshot[];
	futuro: Snapshot[];

	cargar: (deck: Deck) => void;
	aplicar: (change: (d: Deck) => Partial<Deck>) => void;
	setCartas: (f: (c: DeckCard[]) => DeckCard[]) => void;
	setAjustes: (f: (s: PrintSettings) => PrintSettings) => void;
	/** Cambios que no se deshacen (nombre, texto de la lista). */
	setSinHistorial: (change: Partial<Pick<Deck, "name" | "decklistText">>) => void;
	/**
	 * Cambia cartas sin apuntarlo en el historial: para lo que no es un cambio
	 * del usuario (miniaturas de diseño rehechas). Solo toca las cartas que
	 * siguen siendo el mismo objeto que `antes` (si el usuario las cambió
	 * entretanto, gana su cambio).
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
 * Guarda el deck 800 ms después del último cambio. Un solo guardado en vuelo:
 * si llega otro cambio mientras guarda, al terminar se encadena el siguiente
 * con la última versión. Devuelve la función que lo para.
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
		// Rust está reescribiendo este deck: se espera a que lo devuelva (y
		// si al volver se recargó, ya no hay nada que guardar).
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
			// Si hubo cambios mientras guardaba, sigue sucio.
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
 * Abre el último deck usado o, si no hay (o ya no existe), crea uno nuevo.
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

/** Guarda ya lo que haya pendiente (antes de cambiar de deck). */
export async function saveNow(): Promise<void> {
	const { deck, guardado: saved, version, _marcarGuardado: _markSaved } = useDeck.getState();
	if (!deck || saved === "saved") return;
	if (loan?.id === deck.id) {
		// Mientras Rust lo reemplaza, lo de la pantalla ya no vale; mientras
		// le completa las imágenes, se guarda mezclado con lo que ya bajó.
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
 * **Prestar el deck abierto a Rust.** Cuando Rust escribe en la base un deck
 * con su id (reemplazarlo al importar o recibir otra versión, completar las
 * imágenes que faltan), el autoguardado de la pantalla lo pisaría con la
 * copia vieja. Mientras dura el préstamo no se guarda nada de la pantalla.
 */
type Loan = {
	id: string;
	/** Completar: lo que la persona cambie entretanto se conserva. */
	conservar: boolean;
	/** Las cartas al empezar: las que siguen siendo el mismo objeto no se han tocado. */
	cartas: DeckCard[];
	version: number;
	veces: number;
};
let loan: Loan | null = null;
let saveInFlight: Promise<void> | null = null;
/** La vuelta del último préstamo (volver a leer el deck), mientras dura. */
let returning: Promise<void> | null = null;

/** Lo que devuelve el préstamo: vuelve a leer el deck de Rust. */
export type ReturnDeck = () => Promise<void>;

/**
 * Las cartas tras el préstamo con `conservar`: la de Rust para las que la
 * persona no tocó (siguen siendo el mismo objeto que `antes`), la suya para
 * las demás.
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
 * Antes de que Rust escriba el deck `id`: si es el abierto, guarda lo
 * pendiente, para el autoguardado y devuelve la función que, al terminar
 * (bien o mal), lo vuelve a leer de Rust. Si no es el abierto, `null`.
 * `conservar: false` (reemplazar) tira lo de la pantalla y carga lo de Rust
 * sin historial; `true` (completar) mezcla con `mezclarCartas`.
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
				// Si ya no existe o no se puede leer, se queda lo de la pantalla.
			} finally {
				loan = null;
			}
		})();
		returning = returnJob;
		await returnJob;
		if (returning === returnJob) returning = null;
	};
}

/** Abre otro deck de la biblioteca (guardando antes el actual). */
export async function openDeck(id: string): Promise<Deck> {
	await saveNow();
	const deck = await call("deck_open", { id });
	await call("app_setting_set", { key: "last_deck_id", value: deck.id });
	useDeck.getState().cargar(deck);
	return deck;
}
