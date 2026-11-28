import { type PointerEvent, useEffect, useMemo, useRef } from "react";

/** Lo que tarda en abrirse lo que haría el clic derecho, en ms. */
export const PRESS_MS = 500;
/** Cuánto puede moverse el dedo sin que deje de ser «quieto», en px. */
export const PRESS_TOLERANCE = 8;

export interface PressDetector {
	empezar(x: number, y: number): void;
	mover(x: number, y: number): void;
	cancelar(): void;
	/** ¿Ha saltado la pulsación larga y aún no se ha consumido? */
	consumir(): boolean;
}

/**
 * La pulsación larga, sin React: un dedo (o lápiz) quieto `ms` milisegundos
 * dispara `alDisparar`; moverse más de `tolerancia` px, soltar o cancelar la
 * deshace. El `ContextMenu` de Radix ya lo hace a 700 ms y sin tolerancia;
 * esto es para todo lo demás, con los mismos 500 ms en toda la app.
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
 * Los manejadores para ponerle la pulsación larga a un elemento. Solo con
 * dedo o lápiz: con el ratón sigue valiendo el clic derecho. Tras saltar, el
 * clic que llega al soltar se descarta (no debe hacer además lo de un toque).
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
