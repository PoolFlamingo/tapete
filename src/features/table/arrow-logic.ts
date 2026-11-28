import type { Arrow } from "@/bindings/Arrow";
import type { CardId } from "@/bindings/CardId";
import type { CardView } from "@/bindings/CardView";
import type { Endpoint } from "@/bindings/Endpoint";
import type { PlayerId } from "@/bindings/PlayerId";

/**
 * Who the end of an arrow belongs to: the targeted player, or whoever controls
 * the card (an arrow to someone else's creature goes, in the end, to that
 * player: it is what says who is being attacked).
 */
export function endpointOwner(
	e: Endpoint,
	cards: Record<CardId, Pick<CardView, "controlador"> | undefined>,
): PlayerId | null {
	if (e.tipo === "jugador") return e.id;
	// The ghost is not a player at the table.
	if (e.tipo === "fantasma" || e.tipo === "otroFantasma") return null;
	return cards[e.id]?.controlador ?? null;
}

/** How many **attack** arrows (from anyone) point at this player or their cards. */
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

/** A valid id for an SVG `<marker>` derived from a color (each color, its own head). */
export function arrowheadId(color: string): string {
	return `punta-${color.replace(/[^a-zA-Z0-9]/g, "")}`;
}

type ScreenPoint = { x: number; y: number };

/**
 * Where an arrow coming from outside enters the battlefield (`w`×`h`), towards
 * the point `toward` (the center of the other table, in this board's
 * coordinates): the point on the edge in that direction from the center,
 * `margin` away from the edge. Without `toward`, top center (the imagined
 * opponent).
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
	// How much the direction has to be stretched to touch the nearest edge.
	const k = Math.min(
		dx === 0 ? Infinity : mx / Math.abs(dx),
		dy === 0 ? Infinity : my / Math.abs(dy),
	);
	return { x: cx + dx * k, y: cy + dy * k };
}
