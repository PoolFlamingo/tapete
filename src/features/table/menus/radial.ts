/**
 * **The ring of the long press** (phone). The geometry, pure: where the buttons go so that the
 * whole ring fits on the screen however close to an edge the finger is.
 */
export const RING_RADIUS = 76;
export const RING_BUTTON = 48;
const RING_MARGIN = 8;

export type Point = { x: number; y: number };

/**
 * The ring's centre: the finger's, moved just enough to keep the ring (its radius plus half a
 * button) inside the viewport with a margin. On a screen too small for it, the middle.
 */
export function ringCenter(
	finger: Point,
	viewport: { w: number; h: number },
	radius = RING_RADIUS,
	button = RING_BUTTON,
): Point {
	const reach = radius + button / 2 + RING_MARGIN;
	const clamp = (v: number, size: number) =>
		size < reach * 2 ? size / 2 : Math.min(Math.max(v, reach), size - reach);
	return { x: clamp(finger.x, viewport.w), y: clamp(finger.y, viewport.h) };
}

/** `n` buttons at equal angles around the centre, the first one on top, clockwise. */
export function ringButtons(center: Point, n: number, radius = RING_RADIUS): Point[] {
	return Array.from({ length: n }, (_, i) => {
		const a = -Math.PI / 2 + (i * 2 * Math.PI) / n;
		return { x: center.x + radius * Math.cos(a), y: center.y + radius * Math.sin(a) };
	});
}
