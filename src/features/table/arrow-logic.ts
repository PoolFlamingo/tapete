import type { Arrow } from "@/bindings/Arrow";
import type { ArrowKind } from "@/bindings/ArrowKind";
import type { CardId } from "@/bindings/CardId";
import type { CardView } from "@/bindings/CardView";
import type { Endpoint } from "@/bindings/Endpoint";
import type { PlayerId } from "@/bindings/PlayerId";
import { markForTranslation } from "@/components/language-provider";

/** The icon of each kind of arrow (on the table, in «My arrows»). */
export const ARROW_ICONS: Record<ArrowKind, string> = {
	attack: "game-icons:crossed-swords",
	target: "game-icons:on-target",
	block: "game-icons:shield",
};

/** The name of each kind of arrow. */
export const ARROW_NAMES: Record<ArrowKind, string> = {
	attack: markForTranslation("Attack"),
	target: markForTranslation("Target"),
	block: markForTranslation("Block##arrow"),
};

/** How each kind of arrow is drawn: width and dashes (a block, dotted; a target, dashed). */
export const ARROW_STROKES: Record<ArrowKind, { width: number; dash?: string }> = {
	attack: { width: 4 },
	target: { width: 2.5, dash: "8 5" },
	block: { width: 3.5, dash: "2 5" },
};

/**
 * Who the end of an arrow belongs to: the targeted player, or whoever controls
 * the card (an arrow to someone else's creature goes, in the end, to that
 * player: it is what says who is being attacked).
 */
export function endpointOwner(
	e: Endpoint,
	cards: Record<CardId, Pick<CardView, "controller"> | undefined>,
): PlayerId | null {
	if (e.type === "player") return e.id;
	// The ghost is not a player at the table.
	if (e.type === "ghost" || e.type === "otherGhost") return null;
	return cards[e.id]?.controller ?? null;
}

type Attacker = Pick<CardView, "controller" | "amount">;

/**
 * How many creatures attack whatever `isTarget` accepts: a pile of tokens is one card with one
 * arrow, and it counts for all of its tokens.
 */
function attackersAt(
	arrows: readonly Arrow[],
	cards: Record<CardId, Attacker | undefined>,
	isTarget: (e: Endpoint) => boolean,
): number {
	let n = 0;
	for (const f of arrows) {
		if (f.kind !== "attack" || !isTarget(f.to)) continue;
		n += f.from.type === "card" ? Math.max(1, cards[f.from.id]?.amount ?? 1) : 1;
	}
	return n;
}

/** How many creatures (anyone's) attack this player or their cards. */
export function attackersOf(
	arrows: readonly Arrow[],
	cards: Record<CardId, Attacker | undefined>,
	player: PlayerId,
): number {
	return attackersAt(arrows, cards, (e) => endpointOwner(e, cards) === player);
}

/** How many creatures attack a ghost: the first one (`null`) or one of the others. */
export function attackersOfGhost(
	arrows: readonly Arrow[],
	cards: Record<CardId, Attacker | undefined>,
	other: number | null,
): number {
	return attackersAt(arrows, cards, (e) =>
		other === null ? e.type === "ghost" : e.type === "otherGhost" && e.id === other,
	);
}

/** A valid id for an SVG `<marker>` derived from a color (each color, its own head). */
export function arrowheadId(color: string): string {
	return `arrowhead-${color.replace(/[^a-zA-Z0-9]/g, "")}`;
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
