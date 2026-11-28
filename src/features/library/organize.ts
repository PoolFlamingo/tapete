import type { DeckDetails } from "@/bindings/DeckDetails";
import type { DeckKind } from "@/bindings/DeckKind";
import type { DeckSummary } from "@/bindings/DeckSummary";
import type { Tag } from "@/bindings/Tag";

/**
 * Filtrar, ordenar y agrupar los decks de la biblioteca. Funciones puras: la
 * pantalla solo pinta lo que salga de aquí. Los detalles (colores, precio…)
 * pueden no haber llegado aún: un deck sin ellos no pasa un filtro que los
 * necesite y va al final al ordenar por ellos.
 */

export type SortOrder =
	| "modificado"
	| "creado"
	| "abierto"
	| "nombre"
	| "cartas"
	| "precio"
	| "coste"
	| "colores";
export type GroupBy = "ninguno" | "etiqueta" | "color" | "clase" | "idioma";
/** Con los colores elegidos: que los tenga todos, que sean exactamente esos o
 *  que no use otros (se puede jugar con ellos). */
export type ColorMatchMode = "incluye" | "exacto" | "dentro";

export type Filters = {
	texto: string;
	etiquetas: string[];
	/** Con varias etiquetas: que tenga todas (y no solo alguna). */
	todasLasEtiquetas: boolean;
	sinEtiqueta: boolean;
	favoritos: boolean;
	/** W U B R G y C (incoloro). */
	colores: string[];
	modoColor: ColorMatchMode;
	clases: DeckKind[];
	/** Legal en este formato (`modern`, `commander`…). */
	formato: string | null;
	idioma: string | null;
	conDisenos: boolean;
	conPropias: boolean;
};

export const EMPTY_FILTERS: Filters = {
	texto: "",
	etiquetas: [],
	todasLasEtiquetas: false,
	sinEtiqueta: false,
	favoritos: false,
	colores: [],
	modoColor: "incluye",
	clases: [],
	formato: null,
	idioma: null,
	conDisenos: false,
	conPropias: false,
};

/** Los filtros del panel (no cuentan el texto ni la barra lateral). */
export function panelFilterCount(f: Filters): number {
	return (
		(f.colores.length > 0 ? 1 : 0) +
		(f.clases.length > 0 ? 1 : 0) +
		(f.formato ? 1 : 0) +
		(f.idioma ? 1 : 0) +
		(f.conDisenos ? 1 : 0) +
		(f.conPropias ? 1 : 0)
	);
}

export function hasFilters(f: Filters): boolean {
	return (
		f.texto.trim() !== "" ||
		f.etiquetas.length > 0 ||
		f.sinEtiqueta ||
		f.favoritos ||
		panelFilterCount(f) > 0
	);
}

export type DetailsById = Record<string, DeckDetails | undefined>;

export const WUBRG = ["W", "U", "B", "R", "G"] as const;

/**
 * Los idiomas de un deck: el elegido a mano si lo hay; si no, los que se
 * calculan de sus cartas (el más usado primero).
 */
export function deckLanguages(d: DeckSummary, x: DeckDetails | undefined): string[] {
	return d.langOverride ? [d.langOverride] : (x?.langs ?? []);
}

/** Sin tildes ni mayúsculas, para buscar. */
export function normalize(s: string): string {
	return s
		.normalize("NFD")
		.replace(/\p{Diacritic}/gu, "")
		.toLowerCase();
}

function matchesColors(id: string[], f: Filters): boolean {
	const chosen = f.colores.filter((c) => c !== "C");
	const colorless = f.colores.includes("C");
	switch (f.modoColor) {
		case "incluye":
			return (!colorless || id.length === 0) && chosen.every((c) => id.includes(c));
		case "exacto":
			return (
				id.length === chosen.length &&
				chosen.every((c) => id.includes(c)) &&
				(!colorless || id.length === 0)
			);
		case "dentro":
			return id.every((c) => chosen.includes(c));
	}
}

/** Lo que se mira al buscar: nombre, portada, notas, etiquetas y cartas. */
function haystack(
	d: DeckSummary,
	det: DeckDetails | undefined,
	names: Map<string, string>,
): string {
	return normalize(
		[
			d.name,
			d.coverName ?? "",
			d.notes,
			...d.tags.map((t) => names.get(t) ?? ""),
			...(det?.cardNames ?? []),
		].join("\n"),
	);
}

export function filterDecks(
	decks: DeckSummary[],
	det: DetailsById,
	tags: Tag[],
	f: Filters,
): DeckSummary[] {
	const names = new Map(tags.map((t) => [t.id, t.name]));
	const words = normalize(f.texto).split(/\s+/).filter(Boolean);
	return decks.filter((d) => {
		if (f.favoritos && !d.pinned) return false;
		if (f.sinEtiqueta && d.tags.length > 0) return false;
		if (f.etiquetas.length > 0) {
			const has = (t: string) => d.tags.includes(t);
			if (f.todasLasEtiquetas ? !f.etiquetas.every(has) : !f.etiquetas.some(has)) return false;
		}
		const x = det[d.id];
		if (words.length > 0) {
			const p = haystack(d, x, names);
			if (!words.every((w) => p.includes(w))) return false;
		}
		if (panelFilterCount(f) > 0) {
			if (!x) return false;
			if (f.colores.length > 0 && !matchesColors(x.colorIdentity, f)) return false;
			if (f.clases.length > 0 && !f.clases.includes(x.kind)) return false;
			if (f.formato && !x.legalFormats.includes(f.formato)) return false;
			if (f.idioma && !deckLanguages(d, x).includes(f.idioma)) return false;
			if (f.conDisenos && x.designed === 0) return false;
			if (f.conPropias && x.custom === 0) return false;
		}
		return true;
	});
}

/** Orden de un grupo de colores: por cuántos y luego WUBRG. */
export function colorsKey(id: string[]): string {
	const pos = id.map((c) => WUBRG.indexOf(c as (typeof WUBRG)[number])).sort((a, b) => a - b);
	return `${id.length}${pos.join("")}`;
}

/** Ordena (copia). Los decks sin el dato van al final, sea cual sea el sentido. */
export function sortDecks(
	decks: DeckSummary[],
	det: DetailsById,
	order: SortOrder,
	ascending: boolean,
	favoritesOnTop = false,
): DeckSummary[] {
	const value = (d: DeckSummary): number | string | null => {
		const x = det[d.id];
		switch (order) {
			case "modificado":
				return d.updatedAt;
			case "creado":
				return d.createdAt;
			case "abierto":
				return d.openedAt;
			case "nombre":
				return normalize(d.name);
			case "cartas":
				return x ? x.deckSize : d.cardCount;
			case "precio":
				return x?.priceEur ?? x?.priceUsd ?? null;
			case "coste":
				return x && x.deckSize - x.lands - x.unknown > 0 ? x.averageCmc : null;
			case "colores":
				return x ? colorsKey(x.colorIdentity) : null;
		}
	};
	const sign = ascending ? 1 : -1;
	return [...decks].sort((a, b) => {
		if (favoritesOnTop && a.pinned !== b.pinned) return a.pinned ? -1 : 1;
		const va = value(a);
		const vb = value(b);
		if (va === null || vb === null) {
			if (va !== vb) return va === null ? 1 : -1;
		} else if (va !== vb) {
			const c =
				typeof va === "string" && typeof vb === "string"
					? va.localeCompare(vb)
					: (va as number) - (vb as number);
			if (c !== 0) return c * sign;
		}
		return normalize(a.name).localeCompare(normalize(b.name));
	});
}

/** De qué es un grupo (la pantalla pone el título). */
export type GroupKey =
	| { tipo: "todos" }
	| { tipo: "etiqueta"; tag: Tag }
	| { tipo: "sinEtiqueta" }
	| { tipo: "color"; colores: string[] }
	| { tipo: "clase"; clase: DeckKind }
	| { tipo: "idioma"; idioma: string }
	| { tipo: "sinDatos" };

export type Group = { id: string; clave: GroupKey; decks: DeckSummary[] };

const DECK_KINDS: DeckKind[] = ["commander", "constructed", "limited"];

/**
 * Reparte los decks (ya filtrados y ordenados) en grupos. Por etiqueta, un
 * deck con varias sale en cada una; los demás, en un solo grupo.
 */
export function groupDecks(
	decks: DeckSummary[],
	det: DetailsById,
	tags: Tag[],
	by: GroupBy,
): Group[] {
	if (by === "ninguno") return [{ id: "todos", clave: { tipo: "todos" }, decks }];
	if (by === "etiqueta") {
		const groups: Group[] = tags
			.map((tag) => ({
				id: `t:${tag.id}`,
				clave: { tipo: "etiqueta" as const, tag },
				decks: decks.filter((d) => d.tags.includes(tag.id)),
			}))
			.filter((g) => g.decks.length > 0);
		const knownTags = new Set(tags.map((t) => t.id));
		const without = decks.filter((d) => !d.tags.some((t) => knownTags.has(t)));
		if (without.length > 0)
			groups.push({ id: "sin-etiqueta", clave: { tipo: "sinEtiqueta" }, decks: without });
		return groups;
	}
	const groupMap = new Map<string, Group>();
	const order: string[] = [];
	const addTo = (id: string, key: GroupKey, d: DeckSummary) => {
		let g = groupMap.get(id);
		if (!g) {
			g = { id, clave: key, decks: [] };
			groupMap.set(id, g);
			order.push(id);
		}
		g.decks.push(d);
	};
	for (const d of decks) {
		const x = det[d.id];
		// El idioma elegido a mano no necesita los detalles.
		if (by === "idioma" && d.langOverride) {
			addTo(`l:${d.langOverride}`, { tipo: "idioma", idioma: d.langOverride }, d);
			continue;
		}
		if (!x) {
			addTo("sin-datos", { tipo: "sinDatos" }, d);
			continue;
		}
		if (by === "color") {
			addTo(`c:${colorsKey(x.colorIdentity)}`, { tipo: "color", colores: x.colorIdentity }, d);
		} else if (by === "clase") {
			addTo(`k:${x.kind}`, { tipo: "clase", clase: x.kind }, d);
		} else {
			const language = deckLanguages(d, x)[0] ?? "";
			addTo(`l:${language}`, { tipo: "idioma", idioma: language }, d);
		}
	}
	// Los grupos sin datos o sin idioma, al final.
	const rank = (g: Group): [number, string] => {
		const c = g.clave;
		if (c.tipo === "sinDatos") return [2, ""];
		if (c.tipo === "color") return [0, colorsKey(c.colores)];
		if (c.tipo === "clase") return [0, String(DECK_KINDS.indexOf(c.clase))];
		if (c.tipo === "idioma") return c.idioma ? [0, c.idioma] : [1, ""];
		return [0, ""];
	};
	return order
		.map((id) => groupMap.get(id) as Group)
		.sort((a, b) => {
			const [ra, sa] = rank(a);
			const [rb, sb] = rank(b);
			return ra - rb || (sa < sb ? -1 : sa > sb ? 1 : 0);
		});
}

/** Cuántos decks hay con cada etiqueta (y sin ninguna, y favoritos). */
export function countDecks(decks: DeckSummary[]): {
	porEtiqueta: Map<string, number>;
	sinEtiqueta: number;
	favoritos: number;
} {
	const countByTag = new Map<string, number>();
	let untaggedCount = 0;
	let favorites = 0;
	for (const d of decks) {
		if (d.pinned) favorites++;
		if (d.tags.length === 0) untaggedCount++;
		for (const t of d.tags) countByTag.set(t, (countByTag.get(t) ?? 0) + 1);
	}
	return { porEtiqueta: countByTag, sinEtiqueta: untaggedCount, favoritos: favorites };
}

/**
 * La selección tras pulsar `id` con Ctrl (añade o quita) o Mayús (el tramo
 * desde el ancla, en el orden de `visibles`).
 */
export function updateSelection(
	current: string[],
	visibleList: string[],
	id: string,
	anchor: string | null,
	mode: "alternar" | "tramo",
): string[] {
	if (mode === "alternar")
		return current.includes(id) ? current.filter((x) => x !== id) : [...current, id];
	const a = anchor ? visibleList.indexOf(anchor) : -1;
	const b = visibleList.indexOf(id);
	if (a < 0 || b < 0) return current.includes(id) ? current : [...current, id];
	const range = visibleList.slice(Math.min(a, b), Math.max(a, b) + 1);
	return [...new Set([...current, ...range])];
}

/**
 * Qué hace pulsar un deck: con Mayús, elegir el tramo; con Ctrl (o Cmd), o con
 * algo ya elegido (el modo selección del dedo), sumar o quitar ese deck; si no,
 * abrirlo.
 */
export function clickIntent(
	chosen: number,
	keys: { shiftKey: boolean; ctrlKey: boolean; metaKey: boolean },
): "tramo" | "alternar" | "abrir" {
	if (keys.shiftKey) return "tramo";
	if (keys.ctrlKey || keys.metaKey || chosen > 0) return "alternar";
	return "abrir";
}

/**
 * Mantener pulsado un deck con el dedo: entra en el modo selección con él
 * elegido. Si ya estaba entre los elegidos, queda como está (no lo quita:
 * quitar es un toque).
 */
export function enterSelection(current: string[], id: string): string[] {
	return current.includes(id) ? current : [...current, id];
}
