import { type PointerEvent, useEffect, useMemo, useRef } from "react";

/** How long it takes to open what a right click would, in ms. */
export const PRESS_MS = 500;
/** How far the finger may move without ceasing to be “still”, in px. */
export const PRESS_TOLERANCE = 8;

export interface PressDetector {
	empezar(x: number, y: number): void;
	mover(x: number, y: number): void;
	cancelar(): void;
	/** Has the long press fired and not been consumed yet? */
	consumir(): boolean;
}

/**
 * The long press, without React: a finger (or pen) held still for `ms` milliseconds fires
 * `onFire`; moving more than `tolerance` px, releasing or cancelling undoes it. Radix's
 * `ContextMenu` already does it at 700 ms and without tolerance; this is for everything else,
 * with the same 500 ms across the app.
 */
export function createDetector(
	onFire: (x: number, y: number) => void,
	ms = PRESS_MS,
	tolerance = PRESS_TOLERANCE,
): PressDetector {
	let timer: ReturnType<typeof setTimeout> | null = null;
	let x0 = 0;
	let y0 = 0;
	let fired = false;
	const stop = () => {
		if (timer !== null) clearTimeout(timer);
		timer = null;
	};
	return {
		empezar(x, y) {
			stop();
			x0 = x;
			y0 = y;
			fired = false;
			timer = setTimeout(() => {
				timer = null;
				fired = true;
				onFire(x0, y0);
			}, ms);
		},
		mover(x, y) {
			if (timer !== null && Math.hypot(x - x0, y - y0) > tolerance) stop();
		},
		cancelar: stop,
		consumir() {
			const wasFired = fired;
			fired = false;
			return wasFired;
		},
	};
}

/**
 * The handlers to give an element the long press. Only with finger or pen: with the mouse
 * right click still applies. After firing, the click that arrives on release is discarded (it
 * must not also do what a tap does).
 */
export function useLongPress(
	onPress: (x: number, y: number) => void,
	options?: { ms?: number; tolerancia?: number },
) {
	const last = useRef(onPress);
	last.current = onPress;
	const detector = useMemo(
		() =>
			createDetector(
				(x, y) => last.current(x, y),
				options?.ms ?? PRESS_MS,
				options?.tolerancia ?? PRESS_TOLERANCE,
			),
		[options?.ms, options?.tolerancia],
	);
	useEffect(() => () => detector.cancelar(), [detector]);
	return {
		onPointerDown: (e: PointerEvent) => {
			if (e.pointerType === "mouse") return;
			detector.empezar(e.clientX, e.clientY);
		},
		onPointerMove: (e: PointerEvent) => detector.mover(e.clientX, e.clientY),
		onPointerUp: () => detector.cancelar(),
		onPointerCancel: () => detector.cancelar(),
		onClickCapture: (e: { preventDefault(): void; stopPropagation(): void }) => {
			if (detector.consumir()) {
				e.preventDefault();
				e.stopPropagation();
			}
		},
	};
}
