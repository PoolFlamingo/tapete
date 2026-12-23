import { create } from "zustand";
import type { DeckKind } from "@/bindings/DeckKind";
import type { DeckSummary } from "@/bindings/DeckSummary";
import type { Tag } from "@/bindings/Tag";
import { useCurrency, usePriceBasis } from "@/features/stats/currency";
import { call, on } from "@/lib/ipc";
import { saveNow } from "@/stores/deck-store";
import { setExperimental } from "@/stores/experimental-store";
import type { DetailsById } from "./organize";

/**
 * The library data: the decks (the cheap part, at once), their details (colors, price… arrive
 * later, from Rust) and the tags. Each action calls Rust and reads back what changes.
 */
type Store = {
	decks: DeckSummary[] | null;
	details: DetailsById;
	tags: Tag[];
	/** Computing the details. */
	counting: boolean;
	load: () => Promise<void>;
	/** Only the list and the tags (after tagging, marking a favorite…). */
	refresh: () => Promise<void>;
	tag: (decks: string[], add: string[], remove: string[]) => Promise<void>;
	createTag: (name: string, color: string, icon?: string | null) => Promise<Tag>;
	editTag: (
		id: string,
		name: string,
		color: string,
		/** If not passed: the icon does not change. */
		icon?: string | null,
	) => Promise<void>;
	removeTag: (id: string) => Promise<void>;
	favorite: (decks: string[], enabled: boolean) => Promise<void>;
	/** The language chosen by hand (`null`: the computed one). */
	language: (decks: string[], lang: string | null) => Promise<void>;
	/** The format chosen by hand (`null`: the one deduced from the cards). */
	setKind: (decks: string[], kind: DeckKind | null) => Promise<void>;
	/** Marks the decks as experimental, or not. */
	setExperimental: (decks: string[], on: boolean) => Promise<void>;
	notes: (id: string, text: string) => Promise<void>;
	cover: (id: string, card: string | null) => Promise<void>;
};

/** How often the library counts again while prices arrive (it counts every deck). */
const RECOUNT_MS = 5000;
let following: Promise<() => void> | null = null;

/**
 * Counts the library again as the background queue saves prices: at most every `RECOUNT_MS`, and
 * once more when it empties; then it stops listening.
 */
function followPrices() {
	if (following) return;
	let last = 0;
	let timer: number | null = null;
	const recount = () => {
		timer = null;
		last = Date.now();
		void loadDetails().catch(() => {});
	};
	following = on("prices://updated", (p) => {
		if (p.pending === 0) {
			if (timer !== null) window.clearTimeout(timer);
			recount();
			void following?.then((stop) => stop());
			following = null;
			return;
		}
		if (timer === null)
			timer = window.setTimeout(recount, Math.max(0, last + RECOUNT_MS - Date.now()));
	});
}

/** The details of every deck, with the prices on the chosen printing. */
async function loadDetails() {
	const v = await call("deck_details", { ids: [], basis: usePriceBasis.getState().basis });
	useLibrary.setState({ details: Object.fromEntries(v.map((d) => [d.id, d])) });
}

/** The combos of a deck arrived (its bracket may be another one): the details again, at most every
 * `RECOUNT_MS`. Rust only counts again the decks that changed. */
let combosTimer: number | null = null;
function followCombos() {
	void on("combos://updated", (c) => {
		if (c.failed || combosTimer !== null) return;
		combosTimer = window.setTimeout(() => {
			combosTimer = null;
			if (useLibrary.getState().decks !== null) void loadDetails().catch(() => {});
		}, RECOUNT_MS);
	});
}
followCombos();

// Another printing to price on: the library's figures change too (if it was loaded).
usePriceBasis.subscribe((s, before) => {
	if (s.basis !== before.basis && useLibrary.getState().decks !== null) {
		void useLibrary.getState().load();
	}
});

export const useLibrary = create<Store>((set, get) => ({
	decks: null,
	details: {},
	tags: [],
	counting: false,
	load: async () => {
		await saveNow();
		await get().refresh();
		set({ counting: true });
		try {
			await loadDetails();
		} finally {
			set({ counting: false });
		}
		// The prices on another printing of the cards that have none yet, queued in the background
		// behind whatever a screen asks for: the details again as they arrive (the library never
		// waits for the network).
		const basis = usePriceBasis.getState().basis;
		const currency = useCurrency.getState().currency;
		call("deck_prices_warm", { basis, currency })
			.then((queued) => queued > 0 && followPrices())
			.catch(() => {});
	},
	refresh: async () => {
		const [decks, tags] = await Promise.all([call("deck_list", {}), call("tag_list", {})]);
		set({ decks, tags: tags });
	},
	tag: async (decks, add, remove) => {
		await call("deck_tags_set", { decks, add, remove });
		await get().refresh();
	},
	createTag: async (name, color, icon) => {
		const t = await call("tag_create", { name, color });
		// One that already existed keeps its icon if no other was chosen.
		if (icon && icon !== t.icon) await call("tag_icon_set", { id: t.id, icon });
		await get().refresh();
		return t;
	},
	editTag: async (id, name, color, icon) => {
		await call("tag_update", { id, name, color });
		if (icon !== undefined) await call("tag_icon_set", { id, icon });
		await get().refresh();
	},
	removeTag: async (id) => {
		await call("tag_delete", { id });
		await get().refresh();
	},
	favorite: async (decks, pinned) => {
		await call("deck_pin", { decks, pinned });
		await get().refresh();
	},
	language: async (decks, lang) => {
		await call("deck_lang_set", { decks, lang });
		await get().refresh();
	},
	setKind: async (decks, kind) => {
		await call("deck_kind_set", { decks, kind });
		await get().refresh();
	},
	setExperimental: async (decks, on) => {
		await setExperimental(decks, on);
		await get().refresh();
	},
	notes: async (id, notes) => {
		await call("deck_notes_set", { id, notes });
		await get().refresh();
	},
	cover: async (id, card) => {
		await call("deck_cover_set", { id, card });
		await get().refresh();
	},
}));
