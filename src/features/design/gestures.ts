import type { FramingChange } from "./framing";

/**
 * The fingers (or the mouse) on the card, without React: with one pointer you drag, and with two
 * you drag and zoom in or out (pinch). Each `tomar` gives what has changed since the previous one,
 * so the caller adds up small steps, just like the mouse wheel. When a finger goes down or up it
 * measures again from scratch: the art does not jump.
 */
export type ScreenPoint = { x: number; y: number };

/** What has changed since the last step: the center of the fingers (px) and the ratio between
 *  the current distance and the previous one (1 = no pinch). */
export type Gesture = { dx: number; dy: number; escala: number };

type Measure = { centro: ScreenPoint; distancia: number };

export function createGestures() {
	const fingers = new Map<number, ScreenPoint>();
	let previous: Measure | null = null;

	// Only the first two count: a third finger changes nothing.
	const measure = (): Measure | null => {
		const [a, b] = [...fingers.values()];
		if (!a) return null;
		if (!b) return { centro: a, distancia: 0 };
		return {
			centro: { x: (a.x + b.x) / 2, y: (a.y + b.y) / 2 },
			distancia: Math.hypot(a.x - b.x, a.y - b.y),
		};
	};

	return {
		/** A finger (or the mouse) touches the card. */
		bajar(id: number, x: number, y: number) {
			fingers.set(id, { x, y });
			previous = measure();
		},
		/** A finger moves. It only records where it is: the change is requested with `tomar`. */
		mover(id: number, x: number, y: number) {
			if (fingers.has(id)) fingers.set(id, { x, y });
		},
		/**
		 * What has changed since last time (`null` if nothing). It is requested once per frame and not
		 * on every move: with two fingers the browser sends one move per finger, and counting them
		 * separately made the center “wobble” and the art drift during a straight pinch.
		 */
		tomar(): Gesture | null {
			const now = measure();
			const before = previous;
			previous = now;
			if (!now || !before) return null;
			const scale =
				before.distancia > 0 && now.distancia > 0 ? now.distancia / before.distancia : 1;
			return {
				dx: now.centro.x - before.centro.x,
				dy: now.centro.y - before.centro.y,
				escala: scale,
			};
		},
		/** A finger is lifted (or cancelled). */
		subir(id: number) {
			fingers.delete(id);
			previous = measure();
		},
		/** How many pointers are touching. */
		cantidad: () => fingers.size,
	};
}

/**
 * The gesture as a framing change: the drag in fractions of the card (`frame`, in px) and the pinch
 * as an addition to the current zoom (`currentZoom` × `escala`), which is what `moveFraming`
 * expects.
 */
export function gestureChange(
	g: Gesture,
	frame: { w: number; h: number },
	currentZoom: number,
): FramingChange {
	const c: FramingChange = { dx: g.dx / Math.max(1, frame.w), dy: g.dy / Math.max(1, frame.h) };
	if (g.escala !== 1) c.zoom = currentZoom * (g.escala - 1);
	return c;
}
