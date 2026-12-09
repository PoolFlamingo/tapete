import { useEffect, useState } from "react";
import type { MatchView } from "@/bindings/MatchView";
import { call } from "@/lib/ipc";
import { useTable } from "@/stores/table-store";

/**
 * **The match** (best of 1, 3 or 5) and changing deck between games. The counting is done
 * by Rust (`table_engine::matches`). There is no sideboard (Pablo, 2026-12-09): what is
 * played is the list; if the game was created allowing it, between two games a player
 * changes deck or list and the others are told.
 */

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

/**
 * Whether "Change deck" is offered when a game ends: the game allows it and there will be
 * another one (a decided match has none). Rust checks it again.
 */
export function offersDeckChange(m: MatchView | null): boolean {
	return (m?.deckChange ?? false) && !(m?.state?.finished ?? false);
}

/** The deck's list must be chosen: Commander with more than 100 cards (like `DeckRules::requires_list`). */
export function requiresList(format: string | null, counted: number): boolean {
	return format === "commander" && counted > 100;
}
