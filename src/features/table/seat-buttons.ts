import { orderAfterShift } from "./local-config";

/**
 * The up and down buttons of a seat row (`SortableRow`), for those who do not
 * drag well with a finger. `null` for one if it is already at the edge (or, in a
 * room, if it would put it before the host, who stays first: `first` = 1).
 */
export function seatButtons(
	n: number,
	i: number,
	reorder: (order: number[]) => void,
	first = 0,
): { upload: (() => void) | null; download: (() => void) | null } {
	const moveUp = orderAfterShift(n, i, -1, first);
	const moveDown = orderAfterShift(n, i, 1, first);
	return {
		upload: moveUp ? () => reorder(moveUp) : null,
		download: moveDown ? () => reorder(moveDown) : null,
	};
}
