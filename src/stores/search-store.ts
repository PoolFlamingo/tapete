import { create } from "zustand";
import type { CardFilters } from "@/bindings/CardFilters";
import type { CardSummary } from "@/bindings/CardSummary";
import { DEFAULT_FILTERS, hasCriteria } from "@/features/search/query";
import { call } from "@/lib/ipc";

/**
 * La pantalla «Buscar». Aquí y no en el componente porque cambiar de pestaña
 * la desmonta y lo buscado tiene que seguir ahí al volver.
 */
type State = {
	filtros: CardFilters;
	/** `null` = todavía no se ha buscado nada. */
	resultados: CardSummary[] | null;
	total: number;
	pagina: number;
	hayMas: boolean;
	buscando: boolean;
	/** Falló al pedir la página siguiente: ya no se pide sola al bajar. */
	falloAlSeguir: boolean;
	/** La carta cuya ficha está abierta. */
	ficha: string | null;
	poner: (change: Partial<CardFilters>) => void;
	quitarFiltros: () => void;
	/** Busca desde el principio; si falla, se lanza el error para enseñarlo. */
	buscar: () => Promise<void>;
	/** Pide la página siguiente; si falla, se lanza el error para enseñarlo. */
	seguir: () => Promise<void>;
	abrirFicha: (id: string | null) => void;
};

/** La última búsqueda pedida: lo que llegue de una anterior se tira. */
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
	// El texto y el orden no son filtros: se quedan.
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
				// Scryfall puede repetir una carta entre páginas si su índice cambia.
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
