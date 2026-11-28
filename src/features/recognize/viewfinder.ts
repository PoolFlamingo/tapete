/**
 * The geometry of the live scanner (pure, with tests): the guide frame and where the card Rust sees
 * falls on screen.
 */
import type { Point } from "@/bindings/Point";

/** Proportion of a Magic card (63 × 88 mm). */
const ASPECT_RATIO = 63 / 88;

/** The guide frame: a centered card taking at most 75 % of the box. */
export function guideFrame(w: number, h: number): { x: number; y: number; w: number; h: number } {
	const width = Math.min(w * 0.75, h * 0.75 * ASPECT_RATIO);
	const height = width / ASPECT_RATIO;
	return { x: (w - width) / 2, y: (h - height) / 2, w: width, h: height };
}

/**
 * The corners (in fractions of the `width × height` frame) in pixels of the viewfinder box. The
 * preview fills the screen, cropping what is left over on the sides (CameraX's `FILL_CENTER`), so
 * it is fitted the same way; `origin` is where the box starts on screen.
 */
export function fitCorners(
	corners: Point[],
	width: number,
	height: number,
	screenSize: { w: number; h: number },
	origin: { left: number; top: number } = { left: 0, top: 0 },
): Point[] {
	const scale = Math.max(screenSize.w / Math.max(1, width), screenSize.h / Math.max(1, height));
	const w = width * scale;
	const h = height * scale;
	const x0 = (screenSize.w - w) / 2 - origin.left;
	const y0 = (screenSize.h - h) / 2 - origin.top;
	return corners.map((p) => ({ x: x0 + p.x * w, y: y0 + p.y * h }));
}
