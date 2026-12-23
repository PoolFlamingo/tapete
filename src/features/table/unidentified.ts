import type { DeckGameLists } from "@/bindings/DeckGameLists";
import type { GameList } from "@/bindings/GameList";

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

/** Whether what is going to be played has cards that only a game with the option plays: those of
 *  the chosen list or, without one, the experimental ones of the whole deck. */
export function hasExperimental(
	l: Pick<DeckGameLists, "lists" | "experimental" | "experimentalIds"> | null | undefined,
	list: string | null | undefined,
): boolean {
	if (!l) return false;
	const chosen = list ? l.lists.find((x) => x.id === list) : undefined;
	return chosen ? namesAny(chosen, l.experimentalIds) : l.experimental.length > 0;
}

/** Whether a list names any of those cards. */
function namesAny(list: Pick<GameList, "commanders" | "cards">, ids: string[]): boolean {
	const those = new Set(ids);
	return [...list.commanders, ...list.cards].some((id) => those.has(id));
}
