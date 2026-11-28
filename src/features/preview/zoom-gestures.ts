import { useEffect } from "react";
import { useUi, ZOOM_MAX, ZOOM_MIN } from "@/stores/ui-store";

/**
 * **Two-finger zoom** in the preview (mobile plan, M3.3). The calculations are pure; the hook only
 * hooks up the viewport's touch events.
 */

export interface ScreenPoint {
	x: number;
	y: number;
}

export function distance(a: ScreenPoint, b: ScreenPoint): number {
	return Math.hypot(a.x - b.x, a.y - b.y);
}

export function midpoint(a: ScreenPoint, b: ScreenPoint): ScreenPoint {
	return { x: (a.x + b.x) / 2, y: (a.y + b.y) / 2 };
}

/**
 * The zoom after a pinch: the starting one times how much the distances between the fingers have
 * changed, within the limits and to two decimals (like `setZoom`).
 */
export function pinchZoom(
	startZoom: number,
	startDistance: number,
	currentDistance: number,
	min = ZOOM_MIN,
	max = ZOOM_MAX,
): number {
	if (startDistance <= 0) return startZoom;
	const z = startZoom * (currentDistance / startDistance);
	return Math.round(Math.max(min, Math.min(max, z)) * 100) / 100;
}

/**
 * Where the scroll ends up on changing the zoom from `before` to `after` so that what is under
 * `point` (relative to the viewport) stays under the fingers.
 */
export function scrollAfterZoom(scroll: number, point: number, before: number, after: number) {
	return (scroll + point) * (after / before) - point;
}

interface Pinch {
	distancia: number;
	zoom: number;
	/** The midpoint at the start, relative to the viewport. */
	centro: ScreenPoint;
	top: number;
	left: number;
}

/**
 * With two fingers on `viewport`: zooms in and out, saving the same `zoom` of the `ui-store` as the
 * wheel and the buttons. With one finger, the usual scroll (`touch-action: pan-x pan-y` turns off
 * the whole-page zoom without removing scrolling).
 */
export function useTouchZoom(viewport: HTMLElement | null, active: boolean) {
	useEffect(() => {
		if (!viewport || !active) return;
		let pinch: Pinch | null = null;
		let pending = 0;
		let last = 1;
		const previous = viewport.style.touchAction;
		viewport.style.touchAction = "pan-x pan-y";

		const fingers = (e: TouchEvent): [ScreenPoint, ScreenPoint] | null => {
			const a = e.touches[0];
			const b = e.touches[1];
			if (!a || !b) return null;
			return [
				{ x: a.clientX, y: a.clientY },
				{ x: b.clientX, y: b.clientY },
			];
		};
		const onStart = (e: TouchEvent) => {
			const d = fingers(e);
			if (!d) return;
			const r = viewport.getBoundingClientRect();
			const m = midpoint(d[0], d[1]);
			pinch = {
				distancia: distance(d[0], d[1]),
				zoom: useUi.getState().zoom,
				centro: { x: m.x - r.left, y: m.y - r.top },
				top: viewport.scrollTop,
				left: viewport.scrollLeft,
			};
			last = pinch.zoom;
		};
		const place = () => {
			pending = 0;
			if (!pinch) return;
			// Two frames: the first lets React paint the new zoom.
			const p = pinch;
			const z = last;
			requestAnimationFrame(() => {
				viewport.scrollTop = scrollAfterZoom(p.top, p.centro.y, p.zoom, z);
				viewport.scrollLeft = scrollAfterZoom(p.left, p.centro.x, p.zoom, z);
			});
		};
		const onMove = (e: TouchEvent) => {
			const d = fingers(e);
			if (!d || !pinch) return;
			// Without this the browser would scroll the sheet with the two fingers.
			if (e.cancelable) e.preventDefault();
			const z = pinchZoom(pinch.zoom, pinch.distancia, distance(d[0], d[1]));
			if (z === last) return;
			last = z;
			useUi.getState().setZoom(z);
			if (pending === 0) pending = requestAnimationFrame(place);
		};
		const onFinished = (e: TouchEvent) => {
			if (e.touches.length < 2) pinch = null;
		};

		viewport.addEventListener("touchstart", onStart, { passive: true });
		viewport.addEventListener("touchmove", onMove, { passive: false });
		viewport.addEventListener("touchend", onFinished, { passive: true });
		viewport.addEventListener("touchcancel", onFinished, { passive: true });
		return () => {
			viewport.style.touchAction = previous;
			viewport.removeEventListener("touchstart", onStart);
			viewport.removeEventListener("touchmove", onMove);
			viewport.removeEventListener("touchend", onFinished);
			viewport.removeEventListener("touchcancel", onFinished);
			if (pending !== 0) cancelAnimationFrame(pending);
		};
	}, [viewport, active]);
}
