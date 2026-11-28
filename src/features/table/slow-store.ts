import { useEffect, useRef, useState } from "react";
import { useTable } from "@/stores/table-store";

type TableStoreState = ReturnType<typeof useTable.getState>;

/** Cada cuántos ms se mira la mesa para las miniaturas (10 por segundo). */
export const MINIATURE_MS = 100;

/**
 * Como `useMesa(selector)`, pero muestreado: mira la mesa como mucho cada
 * `ms` y solo repinta si lo elegido cambió de verdad según `igual`. Es lo que
 * usan las miniaturas, para que 9 tableros pequeños no frenen el grande.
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

/** Dos listas iguales elemento a elemento (por identidad). */
export function sameList<T>(a: readonly T[], b: readonly T[]): boolean {
	return a === b || (a.length === b.length && a.every((x, i) => Object.is(x, b[i])));
}
