import type { CardId } from "@/bindings/CardId";
import type { CardView } from "@/bindings/CardView";

/**
 * **La mano entera del móvil**, agrupada por tipo o por coste. Solo reparte
 * las cartas que ya tiene la mano (el orden dentro de cada grupo es el de la
 * mano); lo que se puede hacer con ellas sigue siendo del motor.
 */

export type HandGrouping = "tipo" | "coste";

/** Los grupos por tipo, en el orden en que se enseñan. */
export const TYPES = [
	"tierra",
	"criatura",
	"planeswalker",
	"instantaneo",
	"conjuro",
	"artefacto",
	"encantamiento",
	"batalla",
	"otro",
] as const;
export type HandCardType = (typeof TYPES)[number];

/** Desde este coste de maná, todas van al mismo grupo («7 o más»). */
export const MAX_COST = 7;

type HandCard = Pick<CardView, "id" | "origen">;

/** El grupo por tipo de una carta: el primero que cuadra (una criatura artefacto es criatura). */
export function handCardType(c: HandCard): HandCardType {
	const i = c.origen?.info;
	if (!i) return "otro";
	// De una carta de dos caras cuenta la de delante.
	const t = (i.tipo ?? "").toLowerCase().split(" // ")[0] ?? "";
	if (i.esTierra) return "tierra";
	if (i.esCriatura) return "criatura";
	if (t.includes("planeswalker")) return "planeswalker";
	if (t.includes("instant")) return "instantaneo";
	if (t.includes("sorcery")) return "conjuro";
	if (t.includes("artifact")) return "artefacto";
	if (t.includes("enchantment")) return "encantamiento";
	if (t.includes("battle")) return "batalla";
	return "otro";
}

/** El coste de maná convertido de una carta, tope en `COSTE_MAXIMO`; las tierras, aparte (`null`). */
export function handCost(c: HandCard): number | null {
	const i = c.origen?.info;
	if (!i || i.esTierra) return null;
	const cmc = Math.round((i.cmcDecimas ?? 0) / 10);
	return Math.min(MAX_COST, Math.max(0, cmc));
}

export type HandGroup =
	| { por: "tipo"; clave: HandCardType; ids: CardId[] }
	| { por: "coste"; clave: number | "tierras"; ids: CardId[] };

/** Los grupos de la mano (sin los vacíos), en orden. */
export function groupHand(cards: HandCard[], by: HandGrouping): HandGroup[] {
	if (by === "tipo") {
		const groups = new Map<HandCardType, CardId[]>();
		for (const c of cards) {
			const t = handCardType(c);
			groups.set(t, [...(groups.get(t) ?? []), c.id]);
		}
		return TYPES.flatMap((key) => {
			const ids = groups.get(key);
			return ids ? [{ por: "tipo" as const, clave: key, ids }] : [];
		});
	}
	const lands: CardId[] = [];
	const costs = new Map<number, CardId[]>();
	for (const c of cards) {
		const cost = handCost(c);
		if (cost === null) lands.push(c.id);
		else costs.set(cost, [...(costs.get(cost) ?? []), c.id]);
	}
	const groups: HandGroup[] = [...costs.entries()]
		.sort((a, b) => a[0] - b[0])
		.map(([key, ids]) => ({ por: "coste" as const, clave: key, ids }));
	return lands.length > 0 ? [{ por: "coste", clave: "tierras", ids: lands }, ...groups] : groups;
}

/**
 * **La mano inicial en una fila** (el mulligan con el móvil de lado): el tamaño de
 * cada carta para que `n` quepan una junto a otra en `ancho` × `alto`, a su
 * proporción (63 × 88) y sin pasar de `maximo` de ancho (el del escritorio).
 */
export function cardInRow(
	width: number,
	height: number,
	n: number,
	gap = 6,
	maximum = 172,
): { w: number; h: number } {
	const k = Math.max(1, n);
	const byWidth = (width - (k - 1) * gap) / k;
	const byHeight = (height * 63) / 88;
	const w = Math.max(24, Math.floor(Math.min(byWidth, byHeight, maximum)));
	return { w, h: Math.floor((w * 88) / 63) };
}
