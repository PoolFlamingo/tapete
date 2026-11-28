import type { DeckDetails } from "@/bindings/DeckDetails";
import type { DeckKind } from "@/bindings/DeckKind";
import type { DeckSummary } from "@/bindings/DeckSummary";
import type { Tag } from "@/bindings/Tag";

/**
 * Filtering, sorting and grouping the library decks. Pure functions: the screen only paints what
 * comes out of here. The details (colors, price…) may not have arrived yet: a deck without them
 * does not pass a filter that needs them, and goes last when sorting by them.
 */

export type SortOrder =
	| "modified"
	| "created"
	| "opened"
	| "name"
	| "cards"
	| "price"
	| "cost"
	| "colors";
export type GroupBy = "none" | "tag" | "color" | "kind" | "language";
/** With the chosen colors: that it has all of them, that they are exactly those, or that it uses
 *  no others (it can be played with them). */
export type ColorMatchMode = "incluye" | "exacto" | "dentro";

export type Filters = {
	text: string;
	tags: string[];
	/** With several tags: that it has all of them (and not just one). */
	allTags: boolean;
	untagged: boolean;
	favorites: boolean;
	/** W U B R G and C (colorless). */
	colors: string[];
	colorMode: ColorMatchMode;
	kinds: DeckKind[];
	/** Legal in this format (`modern`, `commander`…). */
	format: string | null;
	language: string | null;
	withDesigns: boolean;
	withCustom: boolean;
};

export const EMPTY_FILTERS: Filters = {
	text: "",
	tags: [],
	allTags: false,
	untagged: false,
	favorites: false,
	colors: [],
	colorMode: "incluye",
	kinds: [],
	format: null,
	language: null,
	withDesigns: false,
	withCustom: false,
};

/** The panel filters (the text and the sidebar do not count). */
export function panelFilterCount(f: Filters): number {
	return (
		(f.colors.length > 0 ? 1 : 0) +
		(f.kinds.length > 0 ? 1 : 0) +
		(f.format ? 1 : 0) +
		(f.language ? 1 : 0) +
		(f.withDesigns ? 1 : 0) +
		(f.withCustom ? 1 : 0)
	);
}

export function hasFilters(f: Filters): boolean {
	return (
		f.text.trim() !== "" ||
		f.tags.length > 0 ||
		f.untagged ||
		f.favorites ||
		panelFilterCount(f) > 0
	);
}

export type DetailsById = Record<string, DeckDetails | undefined>;

export const WUBRG = ["W", "U", "B", "R", "G"] as const;

/**
 * A deck's languages: the one chosen by hand if any; otherwise, the ones computed from its cards
 * (most used first).
 */
export function deckLanguages(d: DeckSummary, x: DeckDetails | undefined): string[] {
	return d.langOverride ? [d.langOverride] : (x?.langs ?? []);
}

/** Without accents or capitals, for searching. */
export function normalize(s: string): string {
	return s
		.normalize("NFD")
		.replace(/\p{Diacritic}/gu, "")
		.toLowerCase();
}

function matchesColors(id: string[], f: Filters): boolean {
	const chosen = f.colors.filter((c) => c !== "C");
	const colorless = f.colors.includes("C");
	switch (f.colorMode) {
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

/** What is looked at when searching: name, cover, notes, tags and cards. */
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
	const words = normalize(f.text).split(/\s+/).filter(Boolean);
	return decks.filter((d) => {
		if (f.favorites && !d.pinned) return false;
		if (f.untagged && d.tags.length > 0) return false;
		if (f.tags.length > 0) {
			const has = (t: string) => d.tags.includes(t);
			if (f.allTags ? !f.tags.every(has) : !f.tags.some(has)) return false;
		}
		const x = det[d.id];
		if (words.length > 0) {
			const p = haystack(d, x, names);
			if (!words.every((w) => p.includes(w))) return false;
		}
		if (panelFilterCount(f) > 0) {
			if (!x) return false;
			if (f.colors.length > 0 && !matchesColors(x.colorIdentity, f)) return false;
			if (f.kinds.length > 0 && !f.kinds.includes(x.kind)) return false;
			if (f.format && !x.legalFormats.includes(f.format)) return false;
			if (f.language && !deckLanguages(d, x).includes(f.language)) return false;
			if (f.withDesigns && x.designed === 0) return false;
			if (f.withCustom && x.custom === 0) return false;
		}
		return true;
	});
}

/** Order of a color group: by how many and then WUBRG. */
export function colorsKey(id: string[]): string {
	const pos = id.map((c) => WUBRG.indexOf(c as (typeof WUBRG)[number])).sort((a, b) => a - b);
	return `${id.length}${pos.join("")}`;
}

/** Sorts (a copy). Decks without the data go last, whatever the direction. */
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
			case "modified":
				return d.updatedAt;
			case "created":
				return d.createdAt;
			case "opened":
				return d.openedAt;
			case "name":
				return normalize(d.name);
			case "cards":
				return x ? x.deckSize : d.cardCount;
			case "price":
				return x?.priceEur ?? x?.priceUsd ?? null;
			case "cost":
				return x && x.deckSize - x.lands - x.unknown > 0 ? x.averageCmc : null;
			case "colors":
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

/** What a group is of (the screen supplies the title). */
export type GroupKey =
	| { kind: "todos" }
	| { kind: "etiqueta"; tag: Tag }
	| { kind: "sinEtiqueta" }
	| { kind: "color"; colors: string[] }
	| { kind: "clase"; deckKind: DeckKind }
	| { kind: "idioma"; language: string }
	| { kind: "sinDatos" };

export type Group = { id: string; key: GroupKey; decks: DeckSummary[] };

const DECK_KINDS: DeckKind[] = ["commander", "constructed", "limited"];

/**
 * Splits the decks (already filtered and sorted) into groups. By tag, a deck with several appears
 * in each one; the others, in a single group.
 */
export function groupDecks(
	decks: DeckSummary[],
	det: DetailsById,
	tags: Tag[],
	by: GroupBy,
): Group[] {
	if (by === "none") return [{ id: "todos", key: { kind: "todos" }, decks }];
	if (by === "tag") {
		const groups: Group[] = tags
			.map((tag) => ({
				id: `t:${tag.id}`,
				key: { kind: "etiqueta" as const, tag },
				decks: decks.filter((d) => d.tags.includes(tag.id)),
			}))
			.filter((g) => g.decks.length > 0);
		const knownTags = new Set(tags.map((t) => t.id));
		const without = decks.filter((d) => !d.tags.some((t) => knownTags.has(t)));
		if (without.length > 0)
			groups.push({ id: "sin-etiqueta", key: { kind: "sinEtiqueta" }, decks: without });
		return groups;
	}
	const groupMap = new Map<string, Group>();
	const order: string[] = [];
	const addTo = (id: string, key: GroupKey, d: DeckSummary) => {
		let g = groupMap.get(id);
		if (!g) {
			g = { id, key: key, decks: [] };
			groupMap.set(id, g);
			order.push(id);
		}
		g.decks.push(d);
	};
	for (const d of decks) {
		const x = det[d.id];
		// The language chosen by hand does not need the details.
		if (by === "language" && d.langOverride) {
			addTo(`l:${d.langOverride}`, { kind: "idioma", language: d.langOverride }, d);
			continue;
		}
		if (!x) {
			addTo("sin-datos", { kind: "sinDatos" }, d);
			continue;
		}
		if (by === "color") {
			addTo(`c:${colorsKey(x.colorIdentity)}`, { kind: "color", colors: x.colorIdentity }, d);
		} else if (by === "kind") {
			addTo(`k:${x.kind}`, { kind: "clase", deckKind: x.kind }, d);
		} else {
			const language = deckLanguages(d, x)[0] ?? "";
			addTo(`l:${language}`, { kind: "idioma", language: language }, d);
		}
	}
	// Groups without data or without a language, at the end.
	const rank = (g: Group): [number, string] => {
		const c = g.key;
		if (c.kind === "sinDatos") return [2, ""];
		if (c.kind === "color") return [0, colorsKey(c.colors)];
		if (c.kind === "clase") return [0, String(DECK_KINDS.indexOf(c.deckKind))];
		if (c.kind === "idioma") return c.language ? [0, c.language] : [1, ""];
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

/** How many decks there are with each tag (and with none, and favorites). */
export function countDecks(decks: DeckSummary[]): {
	byTag: Map<string, number>;
	untagged: number;
	favorites: number;
} {
	const countByTag = new Map<string, number>();
	let untaggedCount = 0;
	let favorites = 0;
	for (const d of decks) {
		if (d.pinned) favorites++;
		if (d.tags.length === 0) untaggedCount++;
		for (const t of d.tags) countByTag.set(t, (countByTag.get(t) ?? 0) + 1);
	}
	return { byTag: countByTag, untagged: untaggedCount, favorites: favorites };
}

/**
 * The selection after pressing `id` with Ctrl (adds or removes) or Shift (the range from the
 * anchor, in the order of `visibleList`).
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
 * What pressing a deck does: with Shift, select the range; with Ctrl (or Cmd), or with something
 * already selected (the finger selection mode), add or remove that deck; otherwise, open it.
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
 * Long-pressing a deck with a finger: enters selection mode with it selected. If it was already
 * among the selected, it stays as it is (it is not removed: removing is a tap).
 */
export function enterSelection(current: string[], id: string): string[] {
	return current.includes(id) ? current : [...current, id];
}
