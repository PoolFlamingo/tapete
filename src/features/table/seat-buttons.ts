import { orderAfterShift } from "./local-config";

/**
 * Los botones de subir y bajar de la fila de un asiento (`FilaOrdenable`), para
 * quien no arrastra bien con el dedo. `null` en uno si ya está en el borde (o,
 * en una sala, si lo pondría antes del anfitrión, que se queda el primero:
 * `primero` = 1).
 */
export function seatButtons(
	n: number,
	i: number,
	reorder: (order: number[]) => void,
	first = 0,
): { subir: (() => void) | null; bajar: (() => void) | null } {
	const moveUp = orderAfterShift(n, i, -1, first);
	const moveDown = orderAfterShift(n, i, 1, first);
	return {
		subir: moveUp ? () => reorder(moveUp) : null,
		bajar: moveDown ? () => reorder(moveDown) : null,
	};
}
