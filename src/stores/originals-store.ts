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
	modes: Record<number, true>;
	/** The Scryfall printings of cards without their own image (a replay that saved it without it):
	 *  they are shown with their original, whoever they belong to. */
	withoutImage: Record<string, true>;
	/** The faces in my language for each Scryfall printing (empty: there is no other). */
	faces: Record<string, ImageRef[]>;
	/** The (card) language of `caras`; if the interface changes, it is redone. */
	language: string | null;
	activate: (player: PlayerId, enabled: boolean) => void;
	receive: (o: TableOriginal) => void;
	setWithoutImage: (ids: string[]) => void;
	/** Discards what was resolved (another language). */
	forgetFaces: (language: string) => void;
	clear: () => void;
};

export const useOriginals = create<OriginalsStore>((set, get) => ({
	modes: {},
	withoutImage: {},
	faces: {},
	language: null,
	activate: (player, enabled) => {
		const modes = { ...get().modes };
		if (enabled) modes[player] = true;
		else delete modes[player];
		set({ modes: modes });
	},
	receive: (o) => set({ faces: { ...get().faces, [o.scryfallId]: o.faces } }),
	setWithoutImage: (ids) => set({ withoutImage: Object.fromEntries(ids.map((id) => [id, true])) }),
	forgetFaces: (language) => set({ faces: {}, language: language }),
	clear: () => set({ modes: {}, withoutImage: {}, faces: {}, language: null }),
}));

/** Whether this card is shown with its original: because of its owner's mode or because it lacks its image. */
export function wantsOriginal(
	c: CardView,
	o: Pick<OriginalsStore, "modes" | "withoutImage">,
): boolean {
	const id = c.origin?.scryfallId;
	return id != null && (o.modes[c.owner] === true || o.withoutImage[id] === true);
}

/**
 * The card as shown with its owner's mode (or without its own image): if it is from Scryfall
 * and its printing in my language has already been resolved, those faces (missing ones, the
 * ones it already had). If there is nothing to change, the same card.
 */
export function withOriginals(
	c: CardView,
	o: Pick<OriginalsStore, "modes" | "withoutImage" | "faces">,
): CardView {
	const id = c.origin?.scryfallId;
	if (!c.origin || !id || !wantsOriginal(c, o)) return c;
	const fresh = o.faces[id];
	if (!fresh || fresh.length === 0) return c;
	const faces = c.origin.faces.map((base, i) => fresh[i] ?? base);
	if (faces.every((x, i) => x === c.origin?.faces[i])) return c;
	return { ...c, origin: { ...c.origin, faces: faces } };
}
