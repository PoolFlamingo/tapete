import type { GameList } from "@/bindings/GameList";
import type { ListCard } from "@/bindings/ListCard";
import type { ListWarning } from "@/bindings/ListWarning";

/**
 * **Choosing the cards of a game list**, without rules: what is painted and
 * clicked in the editor. The rules (size, copies, identity) are checked by Rust
 * (`mesa::list::check`); here it only helps avoid mistakes: in singleton,
 * choosing a design variant removes the others of the same card.
 */
export type ListChoice = Pick<GameList, "comandantes" | "cartas">;

/** What is chosen when creating a list: the unmarked copies (no variant, optional or sideboard). */
export function defaultChoice(all: ListCard[]): ListChoice {
	return { comandantes: [], cartas: all.filter((c) => !c.marca).map((c) => c.id) };
}

/** The copies the list holds (commanders included). */
export function countCards(e: ListChoice): number {
	return e.comandantes.length + e.cartas.length;
}

/** Chooses or removes a copy. */
export function toggleCard(
	e: ListChoice,
	c: ListCard,
	all: ListCard[],
	singleton: boolean,
): ListChoice {
	if (e.cartas.includes(c.id)) return { ...e, cartas: e.cartas.filter((x) => x !== c.id) };
	// A single copy per card: out with the other variants (and the commander, if it was that one).
	const siblings =
		singleton && !c.sinLimite
			? new Set(all.filter((x) => x.nombre === c.nombre && x.id !== c.id).map((x) => x.id))
			: new Set<string>();
	return {
		comandantes: e.comandantes.filter((x) => x !== c.id && !siblings.has(x)),
		cartas: [...e.cartas.filter((x) => !siblings.has(x)), c.id],
	};
}

/**
 * Chooses or removes a commander (up to two: partners or background). When
 * chosen it leaves the other cards, with its other variants; with two already
 * chosen, the new one replaces the second.
 */
export function toggleCommander(e: ListChoice, c: ListCard, all: ListCard[]): ListChoice {
	if (e.comandantes.includes(c.id))
		return { ...e, comandantes: e.comandantes.filter((x) => x !== c.id) };
	const sameName = new Set(all.filter((x) => x.nombre === c.nombre).map((x) => x.id));
	const others = e.comandantes.filter((x) => !sameName.has(x)).slice(0, 1);
	return {
		comandantes: [...others, c.id],
		cartas: e.cartas.filter((x) => !sameName.has(x)),
	};
}

/** Leaves `k` chosen copies of a card without limit (the basics): the first ones. */
export function withCopies(e: ListChoice, group: ListCard[], k: number): ListChoice {
	const ids = new Set(group.map((c) => c.id));
	const n = Math.max(0, Math.min(k, group.length));
	return {
		comandantes: e.comandantes,
		cartas: [...e.cartas.filter((x) => !ids.has(x)), ...group.slice(0, n).map((c) => c.id)],
	};
}

/** Whether any warning prevents playing (the same as `ListWarning::prevents` in Rust). */
export function blocksStart(a: ListWarning): boolean {
	return (
		a.tipo === "tamano" ||
		a.tipo === "sinComandante" ||
		a.tipo === "demasiadosComandantes" ||
		a.tipo === "repetida"
	);
}
