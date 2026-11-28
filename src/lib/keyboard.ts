/**
 * So the screen keyboard does not cover what is being typed (mobile plan, M2.3).
 *
 * In Android's webview the keyboard only shrinks the `visualViewport`: neither `100%` nor
 * `dvh` notice. So the viewport is measured and left on `<html>`:
 *
 * - `--alto-visible`: the viewport height in px, which the shell uses for its height;
 * - `data-teclado`: present while the keyboard is open (the bottom tab bar hides so as not to
 *   take up space).
 *
 * The calculation (`createKeyboardWatcher`) is pure and is tested without a screen.
 */

/** How much the viewport must have shrunk to say there is a keyboard, in px. */
export const KEYBOARD_THRESHOLD = 120;

export interface ViewportMeasurements {
	/** `window.innerWidth`. */
	ancho: number;
	/** `window.innerHeight`. */
	altoVentana: number;
	/** `visualViewport.height`. */
	altoVisual: number;
	/** `visualViewport.offsetTop`. */
	arriba: number;
	/** Whether a text field has focus (without it there can be no keyboard).
	 *  Without data, as if there were one. */
	editando?: boolean;
}

export interface ViewportState {
	abierto: boolean;
	/** The height left in view, in px. */
	altoVisible: number;
}

/**
 * Remembers the greatest height the window has had at this width (the one without keyboard)
 * and says how much the viewport has shrunk relative to it. Rotating the screen (the width
 * changes) or changing the window height a lot resets it.
 */
export function createKeyboardWatcher() {
	let width = 0;
	let lastWindowHeight = 0;
	let tallest = 0;
	return (m: ViewportMeasurements): ViewportState => {
		// Rotating (the width changes) measures again. If the window height changes with nothing to
		// type into (split screen, floating window), too: with a field focused it may be the
		// keyboard itself shrinking it.
		const windowChanged = m.altoVentana !== lastWindowHeight && m.editando === false;
		if (m.ancho !== width || windowChanged) {
			width = m.ancho;
			lastWindowHeight = m.altoVentana;
			tallest = 0;
		}
		tallest = Math.max(tallest, m.altoVentana, m.altoVisual + m.arriba);
		const covered = tallest - (m.altoVisual + m.arriba);
		const isOpen = covered > KEYBOARD_THRESHOLD && m.editando !== false;
		return {
			abierto: isOpen,
			// With the keyboard, from the top down to where it starts; without it, everything.
			altoVisible: isOpen ? Math.max(0, m.altoVisual + m.arriba) : m.altoVentana,
		};
	};
}

/**
 * The fields brought into view when the keyboard comes up. Not a `textarea`: the card list's
 * grows with the text (without its own scroll) and the browser already brings the cursor into
 * view while typing; forcing the whole field would send it to the beginning.
 */
const FIELD = "input, [contenteditable='true']";

/** Hooks the viewport to `<html>`. Returns how to unhook it. */
export function hookKeyboard(): () => void {
	const viewport = typeof window === "undefined" ? undefined : window.visualViewport;
	if (!viewport) return () => {};
	const root = document.documentElement;
	const watcher = createKeyboardWatcher();
	let frame = 0;
	let wasOpen = false;

	const measure = () => {
		frame = 0;
		const e = watcher({
			ancho: window.innerWidth,
			altoVentana: window.innerHeight,
			altoVisual: viewport.height,
			arriba: viewport.offsetTop,
			editando:
				document.activeElement instanceof HTMLElement &&
				document.activeElement.matches("input, textarea, select, [contenteditable='true']"),
		});
		root.style.setProperty("--alto-visible", `${e.altoVisible}px`);
		if (e.abierto) root.dataset.teclado = "";
		else delete root.dataset.teclado;
		// When the keyboard opens, the field being typed into is brought into view, and keeps being
		// brought for half a second: React sets the dialogs' height (`use-visible-height.ts`) and it
		// shrinks with a ~200 ms transition; with only the first time, a field in a landscape dialog
		// (~150 dp in view) stayed under the keyboard.
		if (e.abierto && !wasOpen) {
			const field = document.activeElement;
			if (field instanceof HTMLElement && field.matches(FIELD)) {
				const target = performance.now() + 500;
				const bringIntoView = () => {
					if (document.activeElement !== field) return;
					field.scrollIntoView({ block: "nearest" });
					if (performance.now() < target) requestAnimationFrame(bringIntoView);
				};
				bringIntoView();
			}
		}
		wasOpen = e.abierto;
	};
	const fetchNow = () => {
		if (frame === 0) frame = requestAnimationFrame(measure);
	};
	viewport.addEventListener("resize", fetchNow);
	viewport.addEventListener("scroll", fetchNow);
	window.addEventListener("orientationchange", fetchNow);
	measure();
	return () => {
		viewport.removeEventListener("resize", fetchNow);
		viewport.removeEventListener("scroll", fetchNow);
		window.removeEventListener("orientationchange", fetchNow);
		if (frame !== 0) cancelAnimationFrame(frame);
		root.style.removeProperty("--alto-visible");
		delete root.dataset.teclado;
	};
}
