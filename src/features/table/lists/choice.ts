import type { GameList } from "@/bindings/GameList";
import type { ListCard } from "@/bindings/ListCard";
import type { ListWarning } from "@/bindings/ListWarning";

/**
 * **Elegir las cartas de una lista para jugar**, sin reglas: lo que se pinta
 * y se pulsa en el editor. Las reglas (tamaño, copias, identidad) las
 * comprueba Rust (`mesa::lista::comprobar`); aquí solo se ayuda a no
 * equivocarse: en singleton, elegir una variante de diseño quita las otras
 * de la misma carta.
 */
export type ListChoice = Pick<GameList, "comandantes" | "cartas">;

/** Lo que se elige al crear una lista: las copias sin marca (ni variante, ni opcional, ni banquillo). */
export function defaultChoice(all: ListCard[]): ListChoice {
	return { comandantes: [], cartas: all.filter((c) => !c.marca).map((c) => c.id) };
}

/** Las copias que lleva la lista (comandantes incluidos). */
export function countCards(e: ListChoice): number {
	return e.comandantes.length + e.cartas.length;
}

/** Elige o quita una copia. */
export function toggleCard(
	e: ListChoice,
	c: ListCard,
	all: ListCard[],
	singleton: boolean,
): ListChoice {
	if (e.cartas.includes(c.id)) return { ...e, cartas: e.cartas.filter((x) => x !== c.id) };
	// Una sola copia por carta: fuera las otras variantes (y el comandante, si era él).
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
 * Elige o quita un comandante (hasta dos: compañeros o trasfondo). Al
 * elegirlo sale de las demás cartas, con sus otras variantes; con dos ya
 * elegidos, el nuevo reemplaza al segundo.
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

/** Deja `k` copias elegidas de una carta sin límite (las básicas): las primeras. */
export function withCopies(e: ListChoice, group: ListCard[], k: number): ListChoice {
	const ids = new Set(group.map((c) => c.id));
	const n = Math.max(0, Math.min(k, group.length));
	return {
		comandantes: e.comandantes,
		cartas: [...e.cartas.filter((x) => !ids.has(x)), ...group.slice(0, n).map((c) => c.id)],
	};
}

/** Si algún aviso impide jugar (lo mismo que `AvisoLista::impide` en Rust). */
export function blocksStart(a: ListWarning): boolean {
	return (
		a.tipo === "tamano" ||
		a.tipo === "sinComandante" ||
		a.tipo === "demasiadosComandantes" ||
		a.tipo === "repetida"
	);
}
