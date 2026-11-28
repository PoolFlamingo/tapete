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
	filtros: CardFilters;
	/** `null` = nothing has been searched yet. */
	resultados: CardSummary[] | null;
	total: number;
	pagina: number;
	hayMas: boolean;
	buscando: boolean;
	/** Requesting the next page failed: it is no longer requested automatically on scrolling down. */
	falloAlSeguir: boolean;
	/** The card whose details are open. */
	ficha: string | null;
	poner: (change: Partial<CardFilters>) => void;
	quitarFiltros: () => void;
	/** Searches from the beginning; if it fails, the error is thrown to be shown. */
	buscar: () => Promise<void>;
	/** Requests the next page; if it fails, the error is thrown to be shown. */
	seguir: () => Promise<void>;
	abrirFicha: (id: string | null) => void;
};

/** The last search requested: whatever arrives from an earlier one is discarded. */
let turn = 0;

export const useSearch = create<State>((set, get) => ({
	filtros: DEFAULT_FILTERS,
	resultados: null,
	total: 0,
	pagina: 1,
	hayMas: false,
	buscando: false,
	falloAlSeguir: false,
	ficha: null,
	poner: (change) => set((s) => ({ filtros: { ...s.filtros, ...change } })),
	// The text and the order are not filters: they stay.
	quitarFiltros: () =>
		set(({ filtros: { texto: text, exacto: exact, orden: order, descendente: descending } }) => ({
			filtros: {
				...DEFAULT_FILTERS,
				texto: text,
				exacto: exact,
				orden: order,
				descendente: descending,
			},
		})),
	buscar: async () => {
		const { filtros: filters } = get();
		const ticket = ++turn;
		if (!hasCriteria(filters)) {
			set({ resultados: null, total: 0, hayMas: false, buscando: false, falloAlSeguir: false });
			return;
		}
		set({ buscando: true, falloAlSeguir: false });
		try {
			const r = await call("search_cards_page", { filters: filters, page: 1 });
			if (ticket !== turn) return;
			set({ resultados: r.cartas, total: r.total, hayMas: r.hayMas, pagina: 1, buscando: false });
		} catch (e) {
			if (ticket !== turn) return;
			set({ resultados: [], total: 0, hayMas: false, buscando: false });
			throw e;
		}
	},
	seguir: async () => {
		const {
			filtros: filters,
			resultados: results,
			pagina: page,
			hayMas: hasMore,
			buscando: searching,
		} = get();
		if (!results || !hasMore || searching) return;
		const ticket = ++turn;
		set({ buscando: true, falloAlSeguir: false });
		try {
			const r = await call("search_cards_page", { filters: filters, page: page + 1 });
			if (ticket !== turn) return;
			set({
				// Scryfall may repeat a card between pages if its index changes.
				resultados: [...results, ...r.cartas.filter((c) => !results.some((x) => x.id === c.id))],
				hayMas: r.hayMas,
				pagina: page + 1,
				buscando: false,
			});
		} catch (e) {
			if (ticket !== turn) return;
			set({ buscando: false, falloAlSeguir: true });
			throw e;
		}
	},
	abrirFicha: (details) => set({ ficha: details }),
}));
