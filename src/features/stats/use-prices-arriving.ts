import { useEffect, useRef } from "react";
import { on } from "@/lib/ipc";

/** How long to gather the arrivals before counting again (a search arrives every second or so). */
const GATHER_MS = 1500;

/**
 * While `pending` prices are still coming from the background queue (`prices://updated`), calls
 * `again` to count with what arrived, at most once every `GATHER_MS`, and once more when the queue
 * empties. Counting again asks Scryfall nothing: Rust reads what the queue saved.
 */
export function usePricesArriving(pending: number, again: () => void) {
	const againRef = useRef(again);
	againRef.current = again;
	useEffect(() => {
		if (pending <= 0) return;
		let timer: number | null = null;
		let stop: (() => void) | null = null;
		let alive = true;
		void on("prices://updated", (p) => {
			if (timer !== null) window.clearTimeout(timer);
			timer = window.setTimeout(
				() => {
					timer = null;
					againRef.current();
				},
				p.pending === 0 ? 0 : GATHER_MS,
			);
		}).then((f) => {
			if (alive) stop = f;
			else f();
		});
		return () => {
			alive = false;
			if (timer !== null) window.clearTimeout(timer);
			stop?.();
		};
	}, [pending > 0]);
}
