/**
 * Opens a slot's menu with a tap. Radix's `ContextMenu` only opens with a right click or with a 700
 * ms long press; for “a tap on the already selected slot” it is sent the same thing it would
 * receive from a right click, at the touched point.
 */
export function openContextMenu(el: Element, x: number, y: number) {
	el.dispatchEvent(
		new MouseEvent("contextmenu", {
			bubbles: true,
			cancelable: true,
			clientX: x,
			clientY: y,
			button: 2,
		}),
	);
}

/**
 * Should a touch click open the menu? Only if the slot was already selected, it is not an empty
 * slot, there is no modifier (it is not a keyboard multiple selection) and it is not the second tap
 * of a double tap (which opens the card editor).
 */
export function tapOpensMenu(o: {
	tactil: boolean;
	estabaSeleccionada: boolean;
	hueco: boolean;
	modificador: boolean;
	toques: number;
}): boolean {
	return o.tactil && o.estabaSeleccionada && !o.hueco && !o.modificador && o.toques < 2;
}
