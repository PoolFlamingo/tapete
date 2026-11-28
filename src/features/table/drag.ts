import type { Destination } from "@/bindings/Destination";
import { destination, positions } from "./actions";
import { type BoardLayout, isInside, pxToPos, type ScreenZone } from "./board-layout";
import { isDrag } from "./gestures";

/**
 * **Where what is dropped goes.** With the table geometry and the drop point,
 * the destination of the `Move` action:
 * - on the battlefield, at that position (0–10,000);
 * - in the library, on top (bottom only with `toBottom`, which is Shift on drop:
 *   dropping a card drawn by mistake on the bottom half does not hide it);
 * - in the hand, at the end;
 * - in graveyard, exile, command or sideboard, on top.
 *
 * `x`, `y`: the drop point, relative to the board.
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
 * A drag starts from this distance: 5 px with the mouse and 8 with a finger
 * (`gestures.ts`). `kind`: the event's `pointerType`.
 */
export function exceedsThreshold(dx: number, dy: number, kind = "mouse"): boolean {
	return isDrag(kind, dx, dy);
}
