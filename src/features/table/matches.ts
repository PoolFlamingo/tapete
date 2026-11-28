import { useEffect, useState } from "react";
import type { MatchView } from "@/bindings/MatchView";
import type { SideboardCard } from "@/bindings/SideboardCard";
import { call } from "@/lib/ipc";
import { useTable } from "@/stores/table-store";

/**
 * **El encuentro** (al mejor de 1, 3 o 5) y el banquillo entre partidas. Las
 * cuentas las hace Rust (`mesa::encuentro`); aquí solo se agrupan las cartas
 * por nombre para elegir cuántas cambiar y se comprueba que salgan tantas
 * como entran antes de mandarlo.
 */

/** Las copias de una misma carta (mismo nombre), con el id de cada una. */
export type CardGroup = { nombre: string; ids: string[] };

/** Cuántas copias de cada carta (por nombre) se cambian. */
export type NameCounts = Record<string, number>;

/** Lo que un jugador cambia: lo que sale del mazo y lo que entra del banquillo. */
export type PlayerSideboarding = { sale: NameCounts; entra: NameCounts };

export const NO_SIDEBOARDING: PlayerSideboarding = { sale: {}, entra: {} };

/** Junta las cartas de igual nombre, en el orden en que llegan. */
export function group(cards: SideboardCard[]): CardGroup[] {
	const by = new Map<string, CardGroup>();
	for (const c of cards) {
		const g = by.get(c.nombre);
		if (g) g.ids.push(c.id);
		else by.set(c.nombre, { nombre: c.nombre, ids: [c.id] });
	}
	return [...by.values()];
}

/** Cambia en `delta` las copias de `nombre`, sin salirse de 0 a `max`. */
export function adjust(counts: NameCounts, name: string, delta: number, max: number): NameCounts {
	const n = Math.max(0, Math.min(max, (counts[name] ?? 0) + delta));
	const { [name]: _, ...rest } = counts;
	return n === 0 ? rest : { ...rest, [name]: n };
}

export function total(counts: NameCounts): number {
	return Object.values(counts).reduce((a, n) => a + n, 0);
}

/** Los ids de las copias que se cambian: las primeras de cada grupo. */
export function idsFor(groups: CardGroup[], counts: NameCounts): string[] {
	return groups.flatMap((g) => g.ids.slice(0, counts[g.nombre] ?? 0));
}

/** Salen tantas cartas como entran (Rust vuelve a comprobarlo). */
export function isValidSideboarding(c: PlayerSideboarding): boolean {
	return total(c.sale) === total(c.entra);
}

export function hasSideboardChange(c: PlayerSideboarding): boolean {
	return total(c.sale) > 0 || total(c.entra) > 0;
}

/** Cómo va la partida y el encuentro, al día: cambia al terminar y al empezar la siguiente partida. */
export function useMatch(): MatchView | null {
	const end = useTable((s) => s.general?.fin ?? null);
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
