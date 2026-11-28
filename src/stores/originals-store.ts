import { create } from "zustand";
import type { CardView } from "@/bindings/CardView";
import type { ImageRef } from "@/bindings/ImageRef";
import type { PlayerId } from "@/bindings/PlayerId";
import type { TableOriginal } from "@/bindings/TableOriginal";

/**
 * **Originals in my language** (E9) on screen: which players' cards are shown with the
 * Scryfall printing in the interface language instead of their proxies, and the faces Rust
 * already resolved for each card. It is only for this screen (not sent to anyone) and is
 * forgotten when the table closes.
 */
type OriginalsStore = {
	/** The players whose cards are shown this way. */
	modos: Record<number, true>;
	/** The Scryfall printings of cards without their own image (a replay that saved it without it):
	 *  they are shown with their original, whoever they belong to. */
	sinImagen: Record<string, true>;
	/** The faces in my language for each Scryfall printing (empty: there is no other). */
	caras: Record<string, ImageRef[]>;
	/** The (card) language of `caras`; if the interface changes, it is redone. */
	idioma: string | null;
	activar: (player: PlayerId, enabled: boolean) => void;
	recibir: (o: TableOriginal) => void;
	ponerSinImagen: (ids: string[]) => void;
	/** Discards what was resolved (another language). */
	olvidarCaras: (language: string) => void;
	limpiar: () => void;
};

export const useOriginals = create<OriginalsStore>((set, get) => ({
	modos: {},
	sinImagen: {},
	caras: {},
	idioma: null,
	activar: (player, enabled) => {
		const modes = { ...get().modos };
		if (enabled) modes[player] = true;
		else delete modes[player];
		set({ modos: modes });
	},
	recibir: (o) => set({ caras: { ...get().caras, [o.scryfallId]: o.caras } }),
	ponerSinImagen: (ids) => set({ sinImagen: Object.fromEntries(ids.map((id) => [id, true])) }),
	olvidarCaras: (language) => set({ caras: {}, idioma: language }),
	limpiar: () => set({ modos: {}, sinImagen: {}, caras: {}, idioma: null }),
}));

/** Whether this card is shown with its original: because of its owner's mode or because it lacks its image. */
export function wantsOriginal(
	c: CardView,
	o: Pick<OriginalsStore, "modos" | "sinImagen">,
): boolean {
	const id = c.origen?.scryfallId;
	return id != null && (o.modos[c.dueno] === true || o.sinImagen[id] === true);
}

/**
 * The card as shown with its owner's mode (or without its own image): if it is from Scryfall
 * and its printing in my language has already been resolved, those faces (missing ones, the
 * ones it already had). If there is nothing to change, the same card.
 */
export function withOriginals(
	c: CardView,
	o: Pick<OriginalsStore, "modos" | "sinImagen" | "caras">,
): CardView {
	const id = c.origen?.scryfallId;
	if (!c.origen || !id || !wantsOriginal(c, o)) return c;
	const fresh = o.caras[id];
	if (!fresh || fresh.length === 0) return c;
	const faces = c.origen.caras.map((base, i) => fresh[i] ?? base);
	if (faces.every((x, i) => x === c.origen?.caras[i])) return c;
	return { ...c, origen: { ...c.origen, caras: faces } };
}
