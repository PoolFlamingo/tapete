import type { CardId } from "@/bindings/CardId";
import type { CardView } from "@/bindings/CardView";
import { type BoardLayout, posToPx } from "./board-layout";

/** Las cartas adjuntas asoman por arriba a la izquierda de su carta. */
export const PEEK = 0.22;

export type FieldSpot = { x: number; y: number; z?: number };

/**
 * **Dónde se pinta cada carta del campo**, en píxeles (el centro): las que
 * tienen posición propia, donde dice el motor, y las adjuntas o amontonadas
 * (`adjuntaA`, `agrupadaBajo`) junto a su carta, asomando por arriba a la
 * izquierda. Lo usan el campo y el arrastre, para que lo adjunto se mueva
 * con su carta con la misma geometría. `hijas`: las de cada carta, en orden.
 */
export function battlefieldSpots(
	ids: readonly CardId[],
	cards: Record<number, CardView | undefined>,
	layout: Pick<BoardLayout, "campo" | "carta">,
): { puestos: Map<CardId, FieldSpot>; hijas: Map<CardId, CardId[]> } {
	const { w, h } = layout.carta;
	const spots = new Map<CardId, FieldSpot>();
	const childIds = new Map<CardId, CardId[]>();
	for (const id of ids) {
		const c = cards[id];
		const parent = c?.adjuntaA ?? c?.agrupadaBajo ?? null;
		if (parent !== null && cards[parent]?.pos)
			childIds.set(parent, [...(childIds.get(parent) ?? []), id]);
	}
	for (const id of ids) {
		const c = cards[id];
		if (!c?.pos) continue;
		const parent = c.adjuntaA ?? c.agrupadaBajo;
		if (parent !== null && cards[parent]?.pos) continue;
		const p = posToPx(layout.campo, c.pos);
		spots.set(id, p);
		(childIds.get(id) ?? []).forEach((childId, i) => {
			const piled = cards[childId]?.agrupadaBajo === id;
			const step = piled ? 4 : PEEK * w;
			spots.set(childId, {
				x: p.x - step * (i + 1),
				y: p.y - (piled ? 4 : PEEK * h) * (i + 1),
				z: Math.max(0, c.z - 1 - i),
			});
		});
	}
	return { puestos: spots, hijas: childIds };
}

/**
 * Lo que acompaña a `llevadas` al arrastrarlas: sus adjuntas y amontonadas
 * (las que ya van entre las llevadas no cuentan).
 */
export function followers(carried: readonly CardId[], childIds: Map<CardId, CardId[]>): CardId[] {
	return carried.flatMap((id) => childIds.get(id) ?? []).filter((h) => !carried.includes(h));
}

/**
 * `ids` más lo que cuelga de ellas desde el campo de otro (el aura de otro
 * jugador sobre mi criatura, mi equipo sobre una criatura que ahora controla
 * otro): se pinta junto a su carta, que es donde está, y no en su campo.
 */
export function withOthersCards(
	ids: readonly CardId[],
	cards: Record<number, CardView | undefined>,
): CardId[] {
	const ownIds = new Set(ids);
	const others: CardId[] = [];
	for (const c of Object.values(cards)) {
		if (!c || ownIds.has(c.id) || c.zona.tipo !== "de" || c.zona.zona !== "campo") continue;
		const parent = c.adjuntaA ?? c.agrupadaBajo;
		if (parent !== null && ownIds.has(parent)) others.push(c.id);
	}
	return others.length === 0 ? [...ids] : [...ids, ...others];
}
