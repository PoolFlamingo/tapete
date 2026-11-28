import { create } from "zustand";
import type { DeckKind } from "@/bindings/DeckKind";
import type { DeckSummary } from "@/bindings/DeckSummary";
import type { Tag } from "@/bindings/Tag";
import { call } from "@/lib/ipc";
import { saveNow } from "@/stores/deck-store";
import type { DetailsById } from "./organize";

/**
 * The library data: the decks (the cheap part, at once), their details (colors, price… arrive
 * later, from Rust) and the tags. Each action calls Rust and reads back what changes.
 */
type Store = {
	decks: DeckSummary[] | null;
	detalles: DetailsById;
	etiquetas: Tag[];
	/** Computing the details. */
	contando: boolean;
	cargar: () => Promise<void>;
	/** Only the list and the tags (after tagging, marking a favorite…). */
	refrescar: () => Promise<void>;
	etiquetar: (decks: string[], add: string[], remove: string[]) => Promise<void>;
	crearEtiqueta: (name: string, color: string, icon?: string | null) => Promise<Tag>;
	editarEtiqueta: (
		id: string,
		name: string,
		color: string,
		/** If not passed: the icon does not change. */
		icon?: string | null,
	) => Promise<void>;
	borrarEtiqueta: (id: string) => Promise<void>;
	favorito: (decks: string[], enabled: boolean) => Promise<void>;
	/** The language chosen by hand (`null`: the computed one). */
	idioma: (decks: string[], lang: string | null) => Promise<void>;
	/** The format chosen by hand (`null`: the one deduced from the cards). */
	clase: (decks: string[], kind: DeckKind | null) => Promise<void>;
	notas: (id: string, text: string) => Promise<void>;
	portada: (id: string, card: string | null) => Promise<void>;
};

export const useLibrary = create<Store>((set, get) => ({
	decks: null,
	detalles: {},
	etiquetas: [],
	contando: false,
	cargar: async () => {
		await saveNow();
		await get().refrescar();
		set({ contando: true });
		try {
			const v = await call("deck_details", { ids: [] });
			set({ detalles: Object.fromEntries(v.map((d) => [d.id, d])) });
		} finally {
			set({ contando: false });
		}
	},
	refrescar: async () => {
		const [decks, tags] = await Promise.all([call("deck_list", {}), call("tag_list", {})]);
		set({ decks, etiquetas: tags });
	},
	etiquetar: async (decks, add, remove) => {
		await call("deck_tags_set", { decks, add, remove });
		await get().refrescar();
	},
	crearEtiqueta: async (name, color, icon) => {
		const t = await call("tag_create", { name, color });
		// One that already existed keeps its icon if no other was chosen.
		if (icon && icon !== t.icon) await call("tag_icon_set", { id: t.id, icon });
		await get().refrescar();
		return t;
	},
	editarEtiqueta: async (id, name, color, icon) => {
		await call("tag_update", { id, name, color });
		if (icon !== undefined) await call("tag_icon_set", { id, icon });
		await get().refrescar();
	},
	borrarEtiqueta: async (id) => {
		await call("tag_delete", { id });
		await get().refrescar();
	},
	favorito: async (decks, pinned) => {
		await call("deck_pin", { decks, pinned });
		await get().refrescar();
	},
	idioma: async (decks, lang) => {
		await call("deck_lang_set", { decks, lang });
		await get().refrescar();
	},
	clase: async (decks, kind) => {
		await call("deck_kind_set", { decks, kind });
		await get().refrescar();
	},
	notas: async (id, notes) => {
		await call("deck_notes_set", { id, notes });
		await get().refrescar();
	},
	portada: async (id, card) => {
		await call("deck_cover_set", { id, card });
		await get().refrescar();
	},
}));
