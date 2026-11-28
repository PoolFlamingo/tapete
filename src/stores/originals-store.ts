import { create } from "zustand";
import type { CardView } from "@/bindings/CardView";
import type { ImageRef } from "@/bindings/ImageRef";
import type { PlayerId } from "@/bindings/PlayerId";
import type { TableOriginal } from "@/bindings/TableOriginal";

/**
 * **Originales en mi idioma** (E9) en pantalla: de qué jugadores se ven las
 * cartas con la impresión de Scryfall en el idioma de la interfaz en vez de
 * sus proxies, y las caras que Rust ya resolvió para cada carta. Es solo de
 * esta pantalla (no se manda a nadie) y se olvida al cerrar la mesa.
 */
type OriginalsStore = {
	/** Los jugadores cuyas cartas se ven así. */
	modos: Record<number, true>;
	/** Las impresiones de Scryfall de las cartas sin su imagen propia (una repetición
	 *  que la guardó sin ella): se ven con su original, sea de quien sea. */
	sinImagen: Record<string, true>;
	/** Las caras en mi idioma de cada impresión de Scryfall (vacío: no hay otra). */
	caras: Record<string, ImageRef[]>;
	/** El idioma (de cartas) de `caras`; si cambia la interfaz, se rehace. */
	idioma: string | null;
	activar: (player: PlayerId, enabled: boolean) => void;
	recibir: (o: TableOriginal) => void;
	ponerSinImagen: (ids: string[]) => void;
	/** Tira lo resuelto (otro idioma). */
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

/** Si esta carta se ve con su original: por el modo de su dueño o porque no tiene su imagen. */
export function wantsOriginal(
	c: CardView,
	o: Pick<OriginalsStore, "modos" | "sinImagen">,
): boolean {
	const id = c.origen?.scryfallId;
	return id != null && (o.modos[c.dueno] === true || o.sinImagen[id] === true);
}

/**
 * La carta tal como se ve con el modo de su dueño (o sin su imagen propia):
 * si es de Scryfall y ya se resolvió su impresión en mi idioma, esas caras
 * (las que falten, las que ya tenía). Si no hay nada que cambiar, la misma carta.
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
