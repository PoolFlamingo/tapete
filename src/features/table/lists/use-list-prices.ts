import { useEffect, useState } from "react";
import type { GameList } from "@/bindings/GameList";
import type { ListPrices } from "@/bindings/ListPrices";
import { call } from "@/lib/ipc";

/**
 * What each of `lists` costs, by list id, computed by Rust over the saved deck. `lists` must be
 * the same array while nothing changes. While it computes again, the previous figures stay.
 */
export function useListPrices(deckId: string, lists: GameList[] | null, delayMs = 0) {
	const [prices, setPrices] = useState<Map<string, ListPrices> | null>(null);
	const [error, setError] = useState<unknown>(null);
	useEffect(() => {
		if (!lists || lists.length === 0) {
			// Nothing to price (or the editor closed): the next one does not start with old figures.
			setPrices(null);
			return;
		}
		let alive = true;
		const id = window.setTimeout(() => {
			call("deck_list_prices", { deck: deckId, lists })
				.then((r) => {
					if (!alive) return;
					setPrices(new Map(r.map((p, i) => [lists[i]?.id ?? "", p])));
					setError(null);
				})
				.catch((e) => alive && setError(e));
		}, delayMs);
		return () => {
			alive = false;
			window.clearTimeout(id);
		};
	}, [deckId, lists, delayMs]);
	return { prices, error };
}
