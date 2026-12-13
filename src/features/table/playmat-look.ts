import type { CSSProperties } from "react";

/**
 * **How far the veil and the blur of a playmat reach** (Pablo, 2026-12-13): a radius from 0 to
 * 100 % that grows from the edges towards the centre, like a vignette. At 100 it covers the whole
 * playmat evenly (what every playmat did before, and what one saved without radii reads as); below
 * it, the centre stays clear and the effect rises gently towards the edges; at 0 there is none.
 * Screen only: the board and the preview of the playmat dialog paint it the same way.
 */

/** The radius that covers everything. */
export const WHOLE = 100;

/** How wide the soft transition between clear and covered is, in % of the ellipse. */
const FADE = 45;

/**
 * Where the mask goes from transparent to opaque, in % of the ellipse that passes through the
 * corners; `null` when it covers everything. It moves continuously with the radius: at 100 the
 * opaque stop reaches the centre (the same as no mask) and at 0 the transparent one reaches the
 * corners (the same as no effect).
 */
export function vignetteStops(radius: number): [number, number] | null {
	const r = Math.min(WHOLE, Math.max(0, radius));
	if (r >= WHOLE) return null;
	const clear = WHOLE - r * ((WHOLE + FADE) / WHOLE);
	return [round(clear), round(clear + FADE)];
}

/** Whether there is anything to paint with this radius. */
export const reaches = (radius: number) => radius > 0;

/** The mask that limits an effect to its radius (nothing when it covers everything). */
export function vignetteMask(radius: number): CSSProperties {
	const stops = vignetteStops(radius);
	if (!stops) return {};
	const image = `radial-gradient(ellipse farthest-corner at center, transparent ${stops[0]}%, black ${stops[1]}%)`;
	return { maskImage: image, WebkitMaskImage: image };
}

const round = (n: number) => Math.round(n * 100) / 100;
