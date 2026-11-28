import type { Destination } from "@/bindings/Destination";
import { destination, positions } from "./actions";
import { type BoardLayout, isInside, pxToPos, type ScreenZone } from "./board-layout";
import { isDrag } from "./gestures";

/**
 * **A dónde va lo que se suelta.** Con la geometría de la mesa y el punto
 * donde se suelta, el destino de la acción `Mover`:
 * - en el campo, a esa posición (0–10.000);
 * - en la biblioteca, arriba (abajo solo con `alFondo`, que es Mayús al soltar:
 *   soltar una carta robada por error en la mitad de abajo no la esconde);
 * - en la mano, al final;
 * - en cementerio, exilio, mando o banquillo, arriba.
 *
 * `x`, `y`: el punto donde se suelta, relativo al tablero.
 */
export function dropDestination(
	d: BoardLayout,
	x: number,
	y: number,
	toBottom = false,
): Destination | null {
	const zones: [ScreenZone, Destination][] = [
		["cementerio", destination("cementerio")],
		["exilio", destination("exilio")],
		["mando", destination("mando")],
		["banquillo", destination("banquillo")],
	];
	const library = d.zonas.biblioteca;
	if (isInside(library, x, y)) {
		return destination("biblioteca", toBottom ? positions.abajo : positions.arriba);
	}
	for (const [n, destinationOf] of zones) if (isInside(d.zonas[n], x, y)) return destinationOf;
	if (isInside(d.mano, x, y)) return destination("mano");
	if (isInside(d.visible ?? d.campo, x, y))
		return destination("campo", positions.campo(pxToPos(d.campo, x, y)));
	return null;
}

/**
 * Un arrastre se empieza a partir de esta distancia: 5 px con el ratón y 8 con
 * el dedo (`gestos.ts`). `tipo`: el `pointerType` del evento.
 */
export function exceedsThreshold(dx: number, dy: number, kind = "mouse"): boolean {
	return isDrag(kind, dx, dy);
}
