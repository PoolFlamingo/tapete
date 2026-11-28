import { useEffect, useState } from "react";
import type { MatchView } from "@/bindings/MatchView";
import type { SideboardCard } from "@/bindings/SideboardCard";
import { call } from "@/lib/ipc";
import { useTable } from "@/stores/table-store";

/**
 * **The match** (best of 1, 3 or 5) and the sideboard between games. The
 * counting is done by Rust (`table_engine::matches`); here the cards are only grouped by
 * name to choose how many to swap, and it is checked that as many go out as come
 * in before sending it.
 */

/** The copies of a same card (same name), with each one's id. */
export type CardGroup = { name: string; ids: string[] };

/** How many copies of each card (by name) are swapped. */
export type NameCounts = Record<string, number>;

/** What a player swaps: what leaves the deck and what comes in from the sideboard. */
export type PlayerSideboarding = { leaves: NameCounts; enters: NameCounts };

export const NO_SIDEBOARDING: PlayerSideboarding = { leaves: {}, enters: {} };

/** Groups cards of the same name, in the order they arrive. */
export function group(cards: SideboardCard[]): CardGroup[] {
	const by = new Map<string, CardGroup>();
	for (const c of cards) {
		const g = by.get(c.name);
		if (g) g.ids.push(c.id);
		else by.set(c.name, { name: c.name, ids: [c.id] });
	}
	return [...by.values()];
}

/** Changes the copies of `name` by `delta`, without leaving 0 to `max`. */
export function adjust(counts: NameCounts, name: string, delta: number, max: number): NameCounts {
	const n = Math.max(0, Math.min(max, (counts[name] ?? 0) + delta));
	const { [name]: _, ...rest } = counts;
	return n === 0 ? rest : { ...rest, [name]: n };
}

export function total(counts: NameCounts): number {
	return Object.values(counts).reduce((a, n) => a + n, 0);
}

/** The ids of the copies being swapped: the first ones of each group. */
export function idsFor(groups: CardGroup[], counts: NameCounts): string[] {
	return groups.flatMap((g) => g.ids.slice(0, counts[g.name] ?? 0));
}

/** As many cards go out as come in (Rust checks it again). */
export function isValidSideboarding(c: PlayerSideboarding): boolean {
	return total(c.leaves) === total(c.enters);
}

export function hasSideboardChange(c: PlayerSideboarding): boolean {
	return total(c.leaves) > 0 || total(c.enters) > 0;
}

/** How the game and match are going, up to date: it changes when the game ends and the next starts. */
export function useMatch(): MatchView | null {
	const end = useTable((s) => s.general?.end ?? null);
	const [v, setV] = useState<MatchView | null>(null);
	useEffect(() => {
		let alive = true;
		call("table_match")
			.then((r) => alive && setV(r))
			.catch(() => alive && setV(null));
		return () => {
			alive = false;
		};
	}, [end]);
	return v;
}
