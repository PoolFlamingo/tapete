import { useCallback, useEffect, useRef, useState } from "react";
import type { GameList } from "@/bindings/GameList";
import type { ListPrices } from "@/bindings/ListPrices";
import { useCurrency, usePriceBasis } from "@/features/stats/currency";
import { usePricesArriving } from "@/features/stats/use-prices-arriving";
import { call } from "@/lib/ipc";

/**
 * What each of `lists` costs, by list id, computed by Rust over the saved deck. `lists` must be
 * the same array while nothing changes. While it computes again, the previous figures stay.
 */
export function useListPrices(deckId: string, lists: GameList[] | null, delayMs = 0) {
	const [prices, setPrices] = useState<Map<string, ListPrices> | null>(null);
	const [error, setError] = useState<unknown>(null);
	const basis = usePriceBasis((b) => b.basis);
	const currency = useCurrency((c) => c.currency);
	const [again, setAgain] = useState(0);
	// The next count asks for every price again («Update prices»).
	const refreshNext = useRef(false);
	useEffect(() => {
		if (!lists || lists.length === 0) {
			// Nothing to price (or the editor closed): the next one does not start with old figures.
			setPrices(null);
			return;
		}
		let alive = true;
		const id = window.setTimeout(() => {
			const refresh = refreshNext.current;
			refreshNext.current = false;
			call("deck_list_prices", { deck: deckId, lists, prices: { basis, currency, refresh } })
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
	}, [deckId, lists, delayMs, basis, currency, again]);
	// Prices still coming from the background queue: priced again as they arrive.
	let pending = 0;
	for (const p of prices?.values() ?? []) pending += p.prices.pending;
	usePricesArriving(pending, () => setAgain((n) => n + 1));
	const refresh = useCallback(() => {
		refreshNext.current = true;
		setAgain((n) => n + 1);
	}, []);
	return { prices, error, refresh };
}
