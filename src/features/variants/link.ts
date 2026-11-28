import type { CardSource } from "@/bindings/CardSource";
import type { CardSourceKind } from "@/bindings/CardSourceKind";
import type { DeckCard } from "@/bindings/DeckCard";
import { externalRefOf, removeDesign, scryfallIdOf } from "@/features/design/groups";
import { call } from "@/lib/ipc";
import { useDeck } from "@/stores/deck-store";

/**
 * **Vincular una carta propia con la carta real de Scryfall.** La imagen
 * sigue siendo la propia; lo que cambia es que la carta «sabe» qué es (nombre,
 * set, tipo…) y cuenta en las estadísticas. Se aplica a todas las copias con
 * la misma imagen.
 */

const isCustom = (c: DeckCard) => c.source.kind === "custom";

/** La carta con la que se vincula: un id de Scryfall o una de otra fuente. */
export type LinkTarget = string | { id: string; fuente?: CardSourceKind | null };

/**
 * ¿Vincular `c` con `destino` la cambia de carta? Entonces su diseño (hecho
 * con los datos de la anterior) ya no vale.
 */
export function changesCard(c: DeckCard, destination: LinkTarget): boolean {
	const d = typeof destination === "string" ? { id: destination, fuente: null } : destination;
	return d.fuente ? externalRefOf(c) !== `${d.fuente}:${d.id}` : scryfallIdOf(c) !== d.id;
}

/**
 * Vincula la carta `id` (y las copias con su misma imagen) con `destino`: un
 * id de Scryfall o una carta de otra fuente (una ficha de Cockatrice).
 * `idiomaImagen`: el idioma de la imagen si se sabe (el pie leído por el
 * OCR); si no, se queda el que tuviera. Una carta con diseño de otra carta
 * lo pierde (vuelve a como era antes de diseñarla, con el vínculo nuevo): si
 * no, el editor seguiría mostrando el diseño de la carta anterior, y «Quitar
 * diseño» le devolvería el vínculo viejo.
 */
export async function link(
	id: string,
	destination: LinkTarget,
	imageLanguage?: string | null,
): Promise<string> {
	const d = typeof destination === "string" ? { id: destination, fuente: null } : destination;
	const meta = d.fuente
		? await call("card_link_external", { source: d.fuente, id: d.id })
		: await call("card_link", { scryfallId: d.id });
	const source: CardSource = d.fuente
		? { kind: "custom", externa: { fuente: d.fuente, id: d.id } }
		: { kind: "custom", scryfallId: d.id };
	const blob = useDeck.getState().deck?.cards.find((c) => c.id === id)?.front?.blob;
	useDeck.getState().setCartas((cs) =>
		cs.map((c) =>
			isCustom(c) && (c.id === id || (blob && c.front?.blob === blob))
				? {
						...(c.design && changesCard(c, destination)
							? removeDesign([c], new Set([c.id]))[0]
							: c),
						source,
						// La imagen es propia: su estado y su idioma no son los de Scryfall.
						meta: {
							...meta,
							imageStatus: null,
							highres: c.meta.highres,
							langFallback: false,
							imageLang: imageLanguage ?? c.meta.imageLang,
						},
					}
				: c,
		),
	);
	return meta.name;
}

/** Quita el vínculo (de esta carta y de sus copias con la misma imagen). */
export function unlink(id: string) {
	const blob = useDeck.getState().deck?.cards.find((c) => c.id === id)?.front?.blob;
	useDeck
		.getState()
		.setCartas((cs) =>
			cs.map((c) =>
				isCustom(c) && (c.id === id || (blob && c.front?.blob === blob))
					? { ...c, source: { kind: "custom" } }
					: c,
			),
		);
}

/** Una carta propia por imagen (las copias van juntas), de entre `ids` o de todo el deck. */
export function customCardsByImage(ids?: string[]): DeckCard[] {
	const filter = ids ? new Set(ids) : null;
	const byImage = new Map<string, DeckCard>();
	for (const c of useDeck.getState().deck?.cards ?? []) {
		if (filter && !filter.has(c.id)) continue;
		if (isCustom(c) && c.front && !byImage.has(c.front.blob)) byImage.set(c.front.blob, c);
	}
	return [...byImage.values()];
}

export const isLinked = (c: DeckCard) =>
	c.source.kind === "custom" && (!!c.source.scryfallId || !!c.source.externa);
