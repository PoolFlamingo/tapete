import type { DeckGameLists } from "@/bindings/DeckGameLists";

/** How many different names are written before «(+n)». */
const MAX_NAMES = 6;

/** The names, one per copy, as they are read: «Marea Nueva ×2, Otra (+3)». */
export function groupedNames(names: string[]): string {
	const times = new Map<string, number>();
	for (const n of names) times.set(n, (times.get(n) ?? 0) + 1);
	const all = [...times].map(([name, n]) => (n > 1 ? `${name} ×${n}` : name));
	const more = all.length - MAX_NAMES;
	return all.slice(0, MAX_NAMES).join(", ") + (more > 0 ? ` (+${more})` : "");
}

/** How many cards the whole deck plays, with the experimental ones and the ones that were not found
 *  if the game plays them. */
export function playedCount(
	l: Pick<DeckGameLists, "counted" | "experimental" | "missing"> | null | undefined,
	unidentified: boolean,
): number {
	return l ? l.counted + (unidentified ? l.experimental.length + l.missing.length : 0) : 0;
}
