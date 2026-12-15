import "@/lib/storage-keys";
import { createContext, useContext } from "react";
import { create, type StoreApi, type UseBoundStore } from "zustand";
import { readUpgraded, upgradeLibraryPrefs } from "@/lib/stored-prefs";
import { EMPTY_FILTERS, type Filters, type GroupBy, type SortOrder } from "./organize";

/** How the library looks: remembered on this device. */
export type LibraryPrefs = {
	view: "grid" | "list";
	sort: SortOrder;
	ascending: boolean;
	groupBy: GroupBy;
	/** Size of the tiles in the grid. */
	size: "s" | "m" | "l";
	sidebar: boolean;
	favoritesFirst: boolean;
};

const STORAGE_KEY = "tapete.biblioteca";
const PLAY_STORAGE_KEY = "tapete.jugar";

export const DEFAULT_PREFS: LibraryPrefs = {
	view: "grid",
	sort: "modified",
	ascending: false,
	groupBy: "none",
	size: "m",
	sidebar: true,
	favoritesFirst: true,
};

function readStored(key: string): LibraryPrefs {
	try {
		const saved = readUpgraded(key, upgradeLibraryPrefs);
		return saved ? { ...DEFAULT_PREFS, ...(saved as Partial<LibraryPrefs>) } : DEFAULT_PREFS;
	} catch {
		return DEFAULT_PREFS;
	}
}

type Store = LibraryPrefs & {
	set: (c: Partial<LibraryPrefs>) => void;
};

function createPrefs(key: string) {
	return create<Store>((set, get) => ({
		...readStored(key),
		set: (c) => {
			set(c);
			const { set: _, ...p } = get();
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
	return o === "name" || o === "colors" || o === "cost";
}

/** The current filters (not remembered between sessions). */
type FiltersStore = {
	filters: Filters;
	setFilters: (c: Partial<Filters>) => void;
	clear: () => void;
};

function createFilters() {
	return create<FiltersStore>((set) => ({
		filters: EMPTY_FILTERS,
		setFilters: (c) => set((s) => ({ filters: { ...s.filters, ...c } })),
		clear: () => set({ filters: EMPTY_FILTERS }),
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
	filters: UseBoundStore<StoreApi<FiltersStore>>;
	/** Prefix of the tutorial anchors (`<x>-bar`…); without it, there are no anchors. */
	anchor: string | null;
};

export const LIBRARY_ORGANIZER: Organizer = {
	prefs: useLibraryPrefs,
	filters: useLibraryFilters,
	anchor: "library",
};

export const PLAY_ORGANIZER: Organizer = {
	prefs: usePlayPrefs,
	filters: usePlayFilters,
	anchor: null,
};

export const OrganizerContext = createContext<Organizer>(LIBRARY_ORGANIZER);

export function usePrefs(): Store {
	return useContext(OrganizerContext).prefs();
}

export function usePrefsSel<T>(f: (s: Store) => T): T {
	return useContext(OrganizerContext).prefs(f);
}

export function useFilters(): FiltersStore {
	return useContext(OrganizerContext).filters();
}

export function useAnchor(name: string): string | undefined {
	const a = useContext(OrganizerContext).anchor;
	return a ? `${a}-${name}` : undefined;
}
