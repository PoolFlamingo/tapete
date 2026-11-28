import type { CardEdits } from "@/bindings/CardEdits";
import type { DeckCard } from "@/bindings/DeckCard";

/**
 * **A qué cartas llega una edición** de «Editar carta»:
 * - `carta`: solo esa.
 * - `copias`: esa y sus copias, las que llevan la misma imagen delante (el
 *   mismo blob). Como la imagen es la misma, se copia todo: giro, encuadre y
 *   retoques.
 * - `todas`: esa entera y, en el resto de cartas con imagen, solo los
 *   retoques de color (el giro y el encuadre de una imagen no valen para otra).
 */
export type Scope = "carta" | "copias" | "todas";

/** Las otras cartas del deck con la misma imagen delante que `carta`. */
export function copiesOf(cards: DeckCard[], card: DeckCard): DeckCard[] {
	const blob = card.front?.blob;
	if (!blob) return [];
	return cards.filter((c) => c.id !== card.id && c.front?.blob === blob);
}

/** Las cartas con la edición aplicada según el alcance. */
export function applyEdits(
	cards: DeckCard[],
	card: DeckCard,
	edits: CardEdits,
	scope: Scope,
): DeckCard[] {
	const blob = card.front?.blob;
	return cards.map((c) => {
		if (c.id === card.id) return { ...c, edits: edits };
		if (scope === "copias" && blob && c.front?.blob === blob) return { ...c, edits: edits };
		if (scope === "todas" && c.front) return { ...c, edits: { ...c.edits, adjust: edits.adjust } };
		return c;
	});
}
