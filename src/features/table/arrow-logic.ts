import type { Arrow } from "@/bindings/Arrow";
import type { CardId } from "@/bindings/CardId";
import type { CardView } from "@/bindings/CardView";
import type { Endpoint } from "@/bindings/Endpoint";
import type { PlayerId } from "@/bindings/PlayerId";

/**
 * De quién es el extremo de una flecha: el jugador al que se apunta, o el que
 * controla la carta (una flecha a una criatura de otro va, en el fondo, a ese
 * jugador: es lo que dice de a quién se ataca).
 */
export function endpointOwner(
	e: Endpoint,
	cards: Record<CardId, Pick<CardView, "controlador"> | undefined>,
): PlayerId | null {
	if (e.tipo === "jugador") return e.id;
	// El fantasma no es un jugador de la mesa.
	if (e.tipo === "fantasma" || e.tipo === "otroFantasma") return null;
	return cards[e.id]?.controlador ?? null;
}

/** Cuántas flechas de **ataque** (de cualquiera) apuntan a este jugador o a sus cartas. */
export function attackersOf(
	arrows: readonly Arrow[],
	cards: Record<CardId, Pick<CardView, "controlador"> | undefined>,
	player: PlayerId,
): number {
	let n = 0;
	for (const f of arrows) {
		if (f.tipo === "ataque" && endpointOwner(f.a, cards) === player) n++;
	}
	return n;
}

/** Un id válido para un `<marker>` de SVG que sale de un color (cada color, su punta). */
export function arrowheadId(color: string): string {
	return `punta-${color.replace(/[^a-zA-Z0-9]/g, "")}`;
}

type ScreenPoint = { x: number; y: number };

/**
 * Dónde entra en el campo (`w`×`h`) una flecha que viene de fuera, hacia el
 * punto `hacia` (el centro de la otra mesa, en las coordenadas de este
 * tablero): el punto del borde en esa dirección desde el centro, a `margen`
 * del borde. Sin `hacia`, arriba en el centro (el rival imaginado).
 */
export function entryFrom(
	w: number,
	h: number,
	toward: ScreenPoint | undefined,
	margin = 24,
): ScreenPoint {
	const cx = w / 2;
	const cy = h / 2;
	if (!toward) return { x: cx, y: Math.min(30, h / 2) };
	const dx = toward.x - cx;
	const dy = toward.y - cy;
	if (dx === 0 && dy === 0) return { x: cx, y: Math.min(30, h / 2) };
	const mx = Math.max(0, cx - margin);
	const my = Math.max(0, cy - margin);
	// Lo que hay que estirar la dirección para tocar el borde más cercano.
	const k = Math.min(
		dx === 0 ? Infinity : mx / Math.abs(dx),
		dy === 0 ? Infinity : my / Math.abs(dy),
	);
	return { x: cx + dx * k, y: cy + dy * k };
}
