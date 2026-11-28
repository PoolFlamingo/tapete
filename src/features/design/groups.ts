import type { BeforeDesign } from "@/bindings/BeforeDesign";
import type { CardDesign } from "@/bindings/CardDesign";
import type { DeckCard } from "@/bindings/DeckCard";
import { duplicateCards } from "@/lib/deck-ops";

/**
 * Las cartas del deck agrupadas como se diseñan: todas las copias de la misma
 * carta de Scryfall (o de la misma ficha de Cockatrice) juntas (un diseño se
 * aplica a todas, salvo «solo esta copia»). Las propias sin vincular van
 * sueltas y no se pueden diseñar.
 */
export type CardGroup = {
	clave: string;
	/** La carta de Scryfall (`null` = propia sin vincular o vinculada a otra fuente). */
	scryfallId: string | null;
	/** Vinculada con una carta (de Scryfall o de otra fuente): se puede diseñar. */
	vinculada: boolean;
	cartas: DeckCard[];
};

export function scryfallIdOf(c: DeckCard): string | null {
	switch (c.source.kind) {
		case "scryfall":
		case "token":
			return c.source.scryfallId;
		case "custom":
			return c.source.scryfallId ?? null;
		default:
			return null;
	}
}

/**
 * La carta de otra fuente (`cockatrice:<id>`) de una propia vinculada a una
 * ficha que Scryfall no tiene.
 */
export function externalRefOf(c: DeckCard): string | null {
	if (c.source.kind !== "custom" || c.source.scryfallId || !c.source.externa) return null;
	return `${c.source.externa.fuente}:${c.source.externa.id}`;
}

/** ¿Se puede diseñar? Vinculada con una carta de Scryfall o de otra fuente. */
export const designable = (c: DeckCard) => scryfallIdOf(c) !== null || externalRefOf(c) !== null;

export function groupCards(cards: DeckCard[]): CardGroup[] {
	const groups = new Map<string, CardGroup>();
	for (const c of cards) {
		if (c.source.kind === "blank") continue;
		const id = scryfallIdOf(c);
		const external = id ? null : externalRefOf(c);
		const key = id ? `s:${id}` : external ? `e:${external}` : `c:${c.id}`;
		const g = groups.get(key);
		if (g) g.cartas.push(c);
		else
			groups.set(key, { clave: key, scryfallId: id, vinculada: !!(id || external), cartas: [c] });
	}
	return [...groups.values()];
}

/**
 * La carta a la que pasan las flechas desde `actual` (la copia que se está
 * diseñando): la primera de la carta siguiente o, con `porCopias`, la copia
 * siguiente aunque sea de la misma carta. Da la vuelta al llegar al final.
 */
export function neighbor(
	eligible: CardGroup[],
	current: string | null,
	dir: 1 | -1,
	byCopies: boolean,
): string | null {
	const ids = byCopies
		? eligible.flatMap((g) => g.cartas.map((c) => c.id))
		: eligible.flatMap((g) => (g.cartas[0] ? [g.cartas[0].id] : []));
	if (ids.length === 0) return null;
	const i = byCopies
		? ids.indexOf(current ?? "")
		: eligible.findIndex((g) => g.cartas.some((c) => c.id === current));
	if (i < 0) return (dir > 0 ? ids[0] : ids[ids.length - 1]) ?? null;
	return ids[(i + dir + ids.length) % ids.length] ?? null;
}

/** El estado de diseño de un grupo (el de su primera copia). */
export type DesignState = "sinVincular" | "sinDiseno" | "borrador" | "listo";

export function stateOf(g: CardGroup): DesignState {
	if (!g.vinculada) return "sinVincular";
	const d = g.cartas[0]?.design;
	if (!d) return "sinDiseno";
	return d.status === "ready" ? "listo" : "borrador";
}

/** Cómo era una carta antes de diseñarla (para «Quitar diseño»). */
export function beforeDesignOf(c: DeckCard): BeforeDesign {
	return (
		c.design?.before ?? {
			source: c.source,
			front: c.front ?? undefined,
			back: c.back,
			edits: c.edits,
		}
	);
}

/** Los números de colección que ya hay en el deck (para numerar el siguiente). */
export function usedNumbers(cards: DeckCard[]): string[] {
	const v: string[] = [];
	for (const c of cards) if (c.design?.footer.number) v.push(c.design.footer.number);
	return v;
}

/**
 * Pone la carta guardada (`nueva`, que devuelve Rust con su miniatura) en el
 * deck: en `principal` y, si `todas`, en las demás copias del grupo, cada una
 * con su propio «antes».
 */
export function applyToDeck(
	cards: DeckCard[],
	group: CardGroup,
	main: string,
	created: DeckCard,
	all: boolean,
): DeckCard[] {
	const ids = new Set(all ? group.cartas.map((c) => c.id) : [main]);
	return cards.map((c) => {
		if (!ids.has(c.id)) return c;
		if (c.id === main) return created;
		const design: CardDesign | undefined = created.design
			? { ...created.design, before: beforeDesignOf(c) }
			: undefined;
		return { ...created, id: c.id, locked: c.locked, design };
	});
}

/**
 * Otra copia de la carta `id`, justo detrás de ella y con una copia de su
 * diseño, marcada como variante de diseño (se imprime, pero no cuenta para el
 * mazo). Si `id` no está, las cartas no cambian.
 */
export function withVariant(cards: DeckCard[], id: string, replacement: string): DeckCard[] {
	return duplicateCards(cards, [id], () => replacement).map((c) =>
		c.id === replacement ? { ...c, marca: "variante" as const } : c,
	);
}

/** Deja las cartas como estaban antes del diseño. */
export function removeDesign(cards: DeckCard[], ids: Set<string>): DeckCard[] {
	return cards.map((c) => {
		if (!ids.has(c.id) || !c.design) return c;
		const a = c.design.before;
		const { design: _removed, ...rest } = c;
		return {
			...rest,
			source: a.source,
			front: a.front ?? null,
			back: a.back,
			edits: a.edits,
		};
	});
}
