import { create } from "zustand";
import type { CardFilters } from "@/bindings/CardFilters";
import type { CardSummary } from "@/bindings/CardSummary";
import { DEFAULT_FILTERS, hasCriteria } from "@/features/search/query";
import { call } from "@/lib/ipc";

/**
 * The «Search» screen. Here and not in the component because switching tabs unmounts it and
 * what was searched has to still be there on return.
 */
type State = {
	filters: CardFilters;
	/** `null` = nothing has been searched yet. */
	results: CardSummary[] | null;
	total: number;
	page: number;
	hayMas: boolean;
	searching: boolean;
	/** Requesting the next page failed: it is no longer requested automatically on scrolling down. */
	followFailure: boolean;
	/** The card whose details are open. */
	details: string | null;
	set: (change: Partial<CardFilters>) => void;
	removeFilters: () => void;
	/** Searches from the beginning; if it fails, the error is thrown to be shown. */
	search: () => Promise<void>;
	/** Requests the next page; if it fails, the error is thrown to be shown. */
	follow: () => Promise<void>;
	openDetails: (id: string | null) => void;
};

/** The last search requested: whatever arrives from an earlier one is discarded. */
let turn = 0;

export const useSearch = create<State>((set, get) => ({
	filters: DEFAULT_FILTERS,
	results: null,
	total: 0,
	page: 1,
	hayMas: false,
	searching: false,
	followFailure: false,
	details: null,
	set: (change) => set((s) => ({ filters: { ...s.filters, ...change } })),
	// The text and the order are not filters: they stay.
	removeFilters: () =>
		set(({ filters: { text, exact, order, descending } }) => ({
			filters: {
				...DEFAULT_FILTERS,
				text: text,
				exact: exact,
				order: order,
				descending: descending,
			},
		})),
	search: async () => {
		const { filters } = get();
		const ticket = ++turn;
		if (!hasCriteria(filters)) {
			set({ results: null, total: 0, hayMas: false, searching: false, followFailure: false });
			return;
		}
		set({ searching: true, followFailure: false });
		try {
			const r = await call("search_cards_page", { filters: filters, page: 1 });
			if (ticket !== turn) return;
			set({ results: r.cards, total: r.total, hayMas: r.hasMore, page: 1, searching: false });
		} catch (e) {
			if (ticket !== turn) return;
			set({ results: [], total: 0, hayMas: false, searching: false });
			throw e;
		}
	},
	follow: async () => {
		const { filters, results, page, hayMas: hasMore, searching } = get();
		if (!results || !hasMore || searching) return;
		const ticket = ++turn;
		set({ searching: true, followFailure: false });
		try {
			const r = await call("search_cards_page", { filters: filters, page: page + 1 });
			if (ticket !== turn) return;
			set({
				// Scryfall may repeat a card between pages if its index changes.
				results: [...results, ...r.cards.filter((c) => !results.some((x) => x.id === c.id))],
				hayMas: r.hasMore,
				page: page + 1,
				searching: false,
			});
		} catch (e) {
			if (ticket !== turn) return;
			set({ searching: false, followFailure: true });
			throw e;
		}
	},
	openDetails: (details) => set({ details: details }),
}));
