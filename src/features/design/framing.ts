import type { ArtFraming } from "@/bindings/ArtFraming";
import type { CardDesign } from "@/bindings/CardDesign";
import type { DesignLang } from "@/bindings/DesignLang";

/** One drag step (in fractions of the card's width and height) or wheel step. */
export type FramingChange = { dx?: number; dy?: number; zoom?: number };

/** Card measurements (mm) the drags are computed with. */
export const CARD_MM = { w: 63, h: 88 };

/** The smallest zoom (`ZOOM_MIN` in Rust): below 1, the whole image fits in its slot. */
export const ZOOM_MIN = 0.1;
export const ZOOM_MAX = 3;

/** The art slot (mm) and the image's aspect ratio. */
export type ArtHole = { w: number; h: number; iw: number; ih: number };

/**
 * How the image covers the slot (the calculation of `paint_art` in Rust): its unrotated size (`rw`,
 * `rh`) and how much is left over on each side of its rotated box (`hx`, `hy`), which is what the
 * offset travels from -1 to 1. With zoom below 1 it is negative: what is missing, and the offset
 * moves it within the slot.
 */
function cover(f: ArtFraming, { w, h, iw, ih }: ArtHole) {
	const a = (f.rotation * Math.PI) / 180;
	const c = Math.abs(Math.cos(a));
	const s = Math.abs(Math.sin(a));
	const zoom = Math.max(ZOOM_MIN, f.zoom);
	const coverScale = Math.max((w * c + h * s) / iw, (w * s + h * c) / ih) * zoom;
	const rw = iw * coverScale;
	const rh = ih * coverScale;
	return {
		rw,
		rh,
		hx: (rw * c + rh * s - w) / 2,
		hy: (rw * s + rh * c - h) / 2,
	};
}

const clampUnit = (v: number) => Math.min(1, Math.max(-1, v));

/**
 * The framing after dragging `dx`/`dy` (fractions of the card's width and height) or turning the
 * wheel. The art follows the mouse 1:1, whatever its zoom or rotation, until it reaches an edge.
 */
export function moveFraming(f: ArtFraming, c: FramingChange, hole: ArtHole): ArtFraming {
	const zoom = Math.min(ZOOM_MAX, Math.max(ZOOM_MIN, f.zoom + (c.zoom ?? 0)));
	const { hx, hy } = cover({ ...f, zoom }, hole);
	// What the mouse moves, in mm; the offset travels the slack.
	const mx = (c.dx ?? 0) * CARD_MM.w;
	const my = (c.dy ?? 0) * CARD_MM.h;
	return {
		...f,
		zoom,
		offsetX: Math.abs(hx) > 1e-6 ? clampUnit(f.offsetX - mx / hx) : f.offsetX,
		offsetY: Math.abs(hy) > 1e-6 ? clampUnit(f.offsetY - my / hy) : f.offsetY,
	};
}

/** Is the slot rotated sideways (the art looks lying down)? */
export const isSideways = (angle: number) => Math.abs(Math.abs(angle) - 90) < 1;

/**
 * The slot as the art sees it (mm), unrotated: on the bottom half of an Aftermath card or on a
 * split card, the piece is rotated and the slot lies sideways. `art` is the slot in fractions of
 * the card, as `design_overlay` gives it.
 */
export function unrotatedHole(art: readonly number[], angle: number): { w: number; h: number } {
	const w = (art[2] ?? 0) * CARD_MM.w;
	const h = (art[3] ?? 0) * CARD_MM.h;
	return isSideways(angle) ? { w: h, h: w } : { w, h };
}

/**
 * A drag on screen (fractions of the card) seen from the piece rotated `angle` degrees (positive,
 * to the right): this way the art follows the mouse even when it is lying down.
 */
export function dragOnPiece(c: FramingChange, angle: number): FramingChange {
	if (!angle || (c.dx === undefined && c.dy === undefined)) return c;
	const a = (angle * Math.PI) / 180;
	const [cos, sin] = [Math.round(Math.cos(a)), Math.round(Math.sin(a))];
	const sx = (c.dx ?? 0) * CARD_MM.w;
	const sy = (c.dy ?? 0) * CARD_MM.h;
	const px = cos * sx + sin * sy;
	const py = -sin * sx + cos * sy;
	return { ...c, dx: px / CARD_MM.w, dy: py / CARD_MM.h };
}

/**
 * What identifies the layer of a design (`design_overlay`): everything but the framing of the art
 * being moved (that of `face`). While only that framing changes, the layer is valid. The others'
 * framing does count: on a composite one, a part's layer has the other part's art painted in with
 * its framing.
 */
export function layerKey(d: CardDesign, face: number, lang: DesignLang): string {
	const sin = {
		...d,
		faces: d.faces.map((f, i) =>
			i === face && f.art ? { ...f, art: { ...f.art, framing: null } } : f,
		),
	};
	return `${face}|${lang}|${JSON.stringify(sin)}`;
}

/** Below 1 the image does not cover the slot: it gets the blurred background. */
export const coversHole = (f: ArtFraming) => f.zoom >= 1;

/** Where the art goes within its slot, for CSS. */
export type ArtGeometry = {
	/** Width and height of the image, in % of the slot. */
	width: number;
	height: number;
	/** Offset from the slot's corner, in % of the image size (what `translate` asks for). */
	tx: number;
	ty: number;
	/** Rotation in degrees around its center. */
	rotation: number;
};

/**
 * The same calculation as `paint_art` in Rust (`tapete-core::design::render`): the image covers the
 * slot (its box, if rotated), with the zoom, and the offset goes from one edge to the other of what
 * is left over. `iw`/`ih` only count for their ratio; `w`/`h` are the slot in any unit.
 */
export function artGeometry(
	f: ArtFraming,
	iw: number,
	ih: number,
	w: number,
	h: number,
): ArtGeometry {
	const { rw, rh, hx, hy } = cover(f, { w, h, iw, ih });
	const dx = clampUnit(f.offsetX) * hx;
	const dy = clampUnit(f.offsetY) * hy;
	// Center of the image and, from there, its corner (unrotated).
	const leftEdge = w / 2 - dx - rw / 2;
	const topEdge = h / 2 - dy - rh / 2;
	return {
		width: (rw / w) * 100,
		height: (rh / h) * 100,
		tx: (leftEdge / rw) * 100,
		ty: (topEdge / rh) * 100,
		rotation: f.rotation,
	};
}
