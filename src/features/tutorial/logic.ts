/**
 * The pure part of the tutorial: where the card goes and which version of each step is told
 * according to how the app is touched. `tutorial.tsx` only paints.
 */

export type Rect = { x: number; y: number; w: number; h: number };

/** Width of the card and distances to the zone and to the edges (px). */
export const WIDTH = 320;
export const GAP = 14;
export const MARGIN = 16;

/**
 * Where the card goes (desktop and tablet): to the right of the zone, to the left, below or above
 * (whichever fits first), and if it does not fit anywhere, in the center.
 */
export function cardPlacement(
	r: Rect | null,
	height: number,
	vw: number,
	vh: number,
): { left: number; top: number } {
	const centered = { left: (vw - WIDTH) / 2, top: Math.max(MARGIN, (vh - height) / 2) };
	if (!r) return centered;
	const clampY = (y: number) => Math.min(Math.max(MARGIN, y), vh - height - MARGIN);
	const clampX = (x: number) => Math.min(Math.max(MARGIN, x), vw - WIDTH - MARGIN);
	if (r.x + r.w + GAP + WIDTH + MARGIN <= vw) return { left: r.x + r.w + GAP, top: clampY(r.y) };
	if (r.x - GAP - WIDTH >= MARGIN) return { left: r.x - GAP - WIDTH, top: clampY(r.y) };
	if (r.y + r.h + GAP + height + MARGIN <= vh) return { left: clampX(r.x), top: r.y + r.h + GAP };
	if (r.y - GAP - height >= MARGIN) return { left: clampX(r.x), top: r.y - GAP - height };
	return centered;
}

/**
 * On mobile the card takes the whole width and sticks to the top or bottom (over the safe areas),
 * on the opposite side from the highlighted zone. Without a zone, at the bottom.
 */
export function mobileSide(r: Rect | null, vh: number): "arriba" | "abajo" {
	if (!r) return "abajo";
	return r.y + r.h / 2 > vh / 2 ? "arriba" : "abajo";
}

/**
 * A tutorial step. `tactil` is what changes when touching with a finger: the text (or the title)
 * without right click, keys or mouse hover, and/or another zone (`ancla: ""` = none, the card comes
 * out in the center).
 */
export interface BaseStep {
	ancla?: string;
	titulo: string;
	texto: string;
	tactil?: { ancla?: string; titulo?: string; texto?: string };
}

export function applyFormFactor<T extends BaseStep>(
	steps: T[],
	touch: boolean,
): Omit<T, "tactil">[] {
	return steps.map((p) => {
		const { tactil: alt, ...rest } = p;
		if (!touch || !alt) return rest;
		return {
			...rest,
			ancla: alt.ancla === undefined ? p.ancla : alt.ancla || undefined,
			titulo: alt.titulo ?? p.titulo,
			texto: alt.texto ?? p.texto,
		};
	});
}
