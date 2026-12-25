/** How long after the focus the system may still undo the selection, in ms. */
const SETTLE_MS = 400;

/**
 * Selects what a field has, for its `onFocus`, so that typing replaces it. `select()` alone is not
 * enough on Linux: the input method (IBus) is told of the focus a little later and WebKitGTK then
 * undoes the selection, so typing 5 over a 1 gave 15. Until the person touches the field, it is
 * selected again.
 */
export function selectOnFocus(e: { currentTarget: HTMLInputElement }) {
	const field = e.currentTarget;
	field.select();
	const again = () => {
		if (document.activeElement !== field) return stop();
		if (field.selectionStart === field.selectionEnd && field.value !== "") field.select();
	};
	const stop = () => {
		window.clearTimeout(timer);
		document.removeEventListener("selectionchange", again);
		for (const type of ["keydown", "beforeinput", "pointerdown", "blur"])
			field.removeEventListener(type, stop);
	};
	const timer = window.setTimeout(stop, SETTLE_MS);
	document.addEventListener("selectionchange", again);
	for (const type of ["keydown", "beforeinput", "pointerdown", "blur"])
		field.addEventListener(type, stop);
}
