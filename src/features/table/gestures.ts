import type { BoardLayout, Rect } from "./board-layout";

/**
 * **The table's finger gestures**, without React (the hook and the components
 * are thin and live in `board.tsx`). What is measured here is the same with the
 * mouse and with a finger, through `pointer events`; only the thresholds change.
 */

/** How far the finger moves before it is a drag, in px (mobile plan, B6.0). */
export const TOUCH_DRAG_THRESHOLD = 8;
/** The same with the mouse or the pen of a tablet with a fine pointer. */
export const MOUSE_DRAG_THRESHOLD = 5;

/** The drag threshold according to what is touching (`PointerEvent.pointerType`). */
export function thresholdFor(kind: string): number {
	return kind === "touch" ? TOUCH_DRAG_THRESHOLD : MOUSE_DRAG_THRESHOLD;
}

/** Has it moved enough to be a drag and not a tap? */
export function isDrag(kind: string, dx: number, dy: number): boolean {
	return Math.hypot(dx, dy) >= thresholdFor(kind);
}

// ── Double tap ──────────────────────────────────────────────────────────

/** How far apart in time two taps can be to be a double tap, in ms. */
export const DOUBLE_TAP_MS = 300;
/** And in space, in px. */
export const DOUBLE_TAP_PX = 30;

export interface DoubleTapDetector {
	/**
	 * Notes a tap on `id` and says whether it is the second of a double tap. After a
	 * double tap, the next one starts from zero (three are not two doubles).
	 */
	toque(id: number, tMs: number, x: number, y: number): boolean;
	forget(): void;
}

export function createDoubleTap(ms = DOUBLE_TAP_MS, px = DOUBLE_TAP_PX): DoubleTapDetector {
	let last: { id: number; t: number; x: number; y: number } | null = null;
	return {
		toque(id, t, x, y) {
			const u = last;
			if (u && u.id === id && t - u.t <= ms && Math.hypot(x - u.x, y - u.y) <= px) {
				last = null;
				return true;
			}
			last = { id, t, x, y };
			return false;
		},
		forget() {
			last = null;
		},
	};
}

// ── Moving and zooming the board with two fingers ─────────────────────────────

export type ScreenPoint = { x: number; y: number };

/**
 * How the battlefield is seen: the zoom `s` (1 = whole) and how far it has been
 * panned (`tx`, `ty`, in screen px, always ≤ 0: the enlarged battlefield never
 * leaves a gap at the edge).
 */
export type BattlefieldView = { s: number; tx: number; ty: number };

export const FULL_VIEW: BattlefieldView = { s: 1, tx: 0, ty: 0 };
export const MIN_ZOOM = 1;
export const MAX_ZOOM = 3;

export function isFullView(v: BattlefieldView): boolean {
	return v.s === 1 && v.tx === 0 && v.ty === 0;
}

/** Clamps the view: zoom between `MIN_ZOOM` and `MAX_ZOOM` and the battlefield always covering `w × h`. */
export function clampView(v: BattlefieldView, w: number, h: number): BattlefieldView {
	const s = Math.max(MIN_ZOOM, Math.min(MAX_ZOOM, v.s));
	const tx = Math.max(w - w * s, Math.min(0, v.tx));
	const ty = Math.max(h - h * s, Math.min(0, v.ty));
	return { s, tx, ty };
}

const midpoint = (a: ScreenPoint, b: ScreenPoint): ScreenPoint => ({
	x: (a.x + b.x) / 2,
	y: (a.y + b.y) / 2,
});
const distance = (a: ScreenPoint, b: ScreenPoint): number => Math.hypot(b.x - a.x, b.y - a.y);

/**
 * The view after moving two fingers: the battlefield point that was under the
 * midpoint of the fingers at the start stays under the midpoint of the fingers
 * now (it zooms in or out with how much they spread and pans with how much they
 * move). The points are relative to the battlefield's corner.
 */
export function twoFingerView(
	initial: { view: BattlefieldView; a: ScreenPoint; b: ScreenPoint },
	now: { a: ScreenPoint; b: ScreenPoint },
	w: number,
	h: number,
): BattlefieldView {
	const d0 = distance(initial.a, initial.b);
	const k = d0 < 1 ? 1 : distance(now.a, now.b) / d0;
	const s = Math.max(MIN_ZOOM, Math.min(MAX_ZOOM, initial.view.s * k));
	const actualScale = s / initial.view.s;
	const m0 = midpoint(initial.a, initial.b);
	const m1 = midpoint(now.a, now.b);
	return clampView(
		{
			s,
			tx: m1.x - actualScale * (m0.x - initial.view.tx),
			ty: m1.y - actualScale * (m0.y - initial.view.ty),
		},
		w,
		h,
	);
}

/**
 * The CSS `transform` (origin top left) that takes what is painted with view
 * `from` to how it would look with view `a`: used while the fingers move, so as
 * not to repaint all the cards on each frame.
 */
export function transformBetween(from: BattlefieldView, a: BattlefieldView): string {
	const k = a.s / from.s;
	return `translate(${a.tx - k * from.tx}px, ${a.ty - k * from.ty}px) scale(${k})`;
}

/**
 * The board layout seen with `v`: `battlefield` becomes the enlarged and panned
 * battlefield (everything that converts engine positions to pixels and back
 * still works without knowing about the zoom), `card` grows with it and
 * `visible` keeps the area actually seen (where something is dropped on the
 * battlefield and what gets clipped).
 */
export function withView(d: BoardLayout, v: BattlefieldView): BoardLayout {
	if (isFullView(v)) return d;
	const battlefield: Rect = {
		x: d.battlefield.x + v.tx,
		y: d.battlefield.y + v.ty,
		w: d.battlefield.w * v.s,
		h: d.battlefield.h * v.s,
	};
	return {
		...d,
		visible: d.battlefield,
		battlefield: battlefield,
		card: { w: d.card.w * v.s, h: d.card.h * v.s },
	};
}

// ── The click that arrives on release after opening a menu ───────────────────────

export interface ClickAfterMenuFilter {
	/** A context menu was opened (right click or long press). */
	menu(): void;
	/** Another tap or press begins: the next click is its own. */
	download(): void;
	/** A click arrives: `true` if it must be discarded (it is the one closing the long press). */
	click(): boolean;
}

/**
 * Holding the finger on something that also does something when tapped (the
 * library draws, a miniature switches boards, a `−` subtracts) opens the menu
 * but, on release, the click arrives too. That click is unwanted: the first one
 * to arrive after opening a menu without another tap in between is discarded.
 */
export function createClickAfterMenuFilter(): ClickAfterMenuFilter {
	let pending = false;
	return {
		menu() {
			pending = true;
		},
		download() {
			pending = false;
		},
		click() {
			const was = pending;
			pending = false;
			return was;
		},
	};
}
