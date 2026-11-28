import type { FramingChange } from "./framing";

/**
 * Los dedos (o el ratón) sobre la carta, sin React: con un puntero se arrastra
 * y con dos se arrastra y se acerca o se aleja (pellizco). Cada `tomar` da lo
 * que ha cambiado desde el anterior, así que quien lo usa suma pasos pequeños,
 * igual que la rueda del ratón. Al entrar o salir un dedo se vuelve a medir
 * desde cero: la ilustración no pega un salto.
 */
export type ScreenPoint = { x: number; y: number };

/** Lo que ha cambiado desde el último paso: el centro de los dedos (px) y la
 *  razón entre la distancia de ahora y la de antes (1 = sin pellizco). */
export type Gesture = { dx: number; dy: number; escala: number };

type Measure = { centro: ScreenPoint; distancia: number };

export function createGestures() {
	const fingers = new Map<number, ScreenPoint>();
	let previous: Measure | null = null;

	// Solo cuentan los dos primeros: un tercer dedo no cambia nada.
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
		/** Un dedo (o el ratón) toca la carta. */
		bajar(id: number, x: number, y: number) {
			fingers.set(id, { x, y });
			previous = measure();
		},
		/** Un dedo se mueve. Solo apunta dónde está: el cambio se pide con `tomar`. */
		mover(id: number, x: number, y: number) {
			if (fingers.has(id)) fingers.set(id, { x, y });
		},
		/**
		 * Lo que ha cambiado desde la última vez (`null` si nada). Se pide una vez
		 * por fotograma y no a cada movimiento: con dos dedos el navegador manda un
		 * movimiento por dedo, y contarlos por separado hacía que el centro
		 * «bailase» y la ilustración se corriese en un pellizco recto.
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
		/** Un dedo se levanta (o se cancela). */
		subir(id: number) {
			fingers.delete(id);
			previous = measure();
		},
		/** Cuántos punteros hay tocando. */
		cantidad: () => fingers.size,
	};
}

/**
 * El gesto como cambio del encuadre: el arrastre en fracciones de la carta
 * (`marco`, en px) y el pellizco como suma al zoom de ahora (`zoom` ×
 * `escala`), que es lo que espera `moverEncuadre`.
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
