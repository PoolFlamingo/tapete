import { useEffect, useRef, useState } from "react";
import { useTable } from "@/stores/table-store";

type TableStoreState = ReturnType<typeof useTable.getState>;

/** Every how many ms the table is checked for the miniatures (10 per second). */
export const MINIATURE_MS = 100;

/**
 * Like `useTable(selector)`, but sampled: it checks the table at most every `ms`
 * and only repaints if what was selected really changed according to `equals`.
 * It is what the miniatures use, so that 9 small boards do not slow down the big
 * one.
 */
export function useSlowTable<T>(
	selector: (m: TableStoreState) => T,
	equals: (a: T, b: T) => boolean = Object.is,
	ms = MINIATURE_MS,
): T {
	const [value, setValue] = useState(() => selector(useTable.getState()));
	const sel = useRef(selector);
	const eq = useRef(equals);
	sel.current = selector;
	eq.current = equals;
	useEffect(() => {
		const look = () => {
			const next = sel.current(useTable.getState());
			setValue((previous) => (eq.current(previous, next) ? previous : next));
		};
		look();
		const i = window.setInterval(look, ms);
		return () => window.clearInterval(i);
	}, [ms]);
	return value;
}

/** Two lists equal element by element (by identity). */
export function sameList<T>(a: readonly T[], b: readonly T[]): boolean {
	return a === b || (a.length === b.length && a.every((x, i) => Object.is(x, b[i])));
}
