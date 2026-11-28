import { createContext, useContext } from "react";
import { create, type StoreApi, type UseBoundStore } from "zustand";
import { EMPTY_FILTERS, type Filters, type GroupBy, type SortOrder } from "./organize";

/** How the library looks: remembered on this device. */
export type LibraryPrefs = {
	vista: "cuadricula" | "lista";
	orden: SortOrder;
	ascendente: boolean;
	agrupar: GroupBy;
	/** Size of the tiles in the grid. */
	tamano: "s" | "m" | "l";
	lateral: boolean;
	favoritosArriba: boolean;
};

const STORAGE_KEY = "proxybuilder.biblioteca";
const PLAY_STORAGE_KEY = "proxybuilder.jugar";

export const DEFAULT_PREFS: LibraryPrefs = {
	vista: "cuadricula",
	orden: "modificado",
	ascendente: false,
	agrupar: "ninguno",
	tamano: "m",
	lateral: true,
	favoritosArriba: true,
};

function readStored(key: string): LibraryPrefs {
	try {
		const raw = localStorage.getItem(key);
		return raw
			? { ...DEFAULT_PREFS, ...(JSON.parse(raw) as Partial<LibraryPrefs>) }
			: DEFAULT_PREFS;
	} catch {
		return DEFAULT_PREFS;
	}
}

type Store = LibraryPrefs & {
	poner: (c: Partial<LibraryPrefs>) => void;
};

function createPrefs(key: string) {
	return create<Store>((set, get) => ({
		...readStored(key),
		poner: (c) => {
			set(c);
			const { poner: _, ...p } = get();
			try {
				localStorage.setItem(key, JSON.stringify(p));
			} catch {
				/* no storage: only this session */
			}
		},
	}));
}

export const useLibraryPrefs = createPrefs(STORAGE_KEY);
/** The ones of the “Play” tab: separate, so that each screen remembers its own. */
export const usePlayPrefs = createPrefs(PLAY_STORAGE_KEY);

/** The natural direction of each sort order (on choosing it). */
export function ascendingByDefault(o: SortOrder): boolean {
	return o === "nombre" || o === "colores" || o === "coste";
}

/** The current filters (not remembered between sessions). */
type FiltersStore = {
	filtros: Filters;
	ponerFiltros: (c: Partial<Filters>) => void;
	limpiar: () => void;
};

function createFilters() {
	return create<FiltersStore>((set) => ({
		filtros: EMPTY_FILTERS,
		ponerFiltros: (c) => set((s) => ({ filtros: { ...s.filtros, ...c } })),
		limpiar: () => set({ filtros: EMPTY_FILTERS }),
	}));
}

export const useLibraryFilters = createFilters();
export const usePlayFilters = createFilters();

/**
 * Which preferences and filters the shared pieces use (toolbar, sidebar, grid, list): the library's
 * ones unless a screen supplies its own.
 */
export type Organizer = {
	prefs: UseBoundStore<StoreApi<Store>>;
	filtros: UseBoundStore<StoreApi<FiltersStore>>;
	/** Prefix of the tutorial anchors (`<x>-barra`…); without it, there are no anchors. */
	ancla: string | null;
};

export const LIBRARY_ORGANIZER: Organizer = {
	prefs: useLibraryPrefs,
	filtros: useLibraryFilters,
	ancla: "biblioteca",
};

export const PLAY_ORGANIZER: Organizer = {
	prefs: usePlayPrefs,
	filtros: usePlayFilters,
	ancla: null,
};

export const OrganizerContext = createContext<Organizer>(LIBRARY_ORGANIZER);

export function usePrefs(): Store {
	return useContext(OrganizerContext).prefs();
}

export function usePrefsSel<T>(f: (s: Store) => T): T {
	return useContext(OrganizerContext).prefs(f);
}

export function useFilters(): FiltersStore {
	return useContext(OrganizerContext).filtros();
}

export function useAnchor(name: string): string | undefined {
	const a = useContext(OrganizerContext).ancla;
	return a ? `${a}-${name}` : undefined;
}
