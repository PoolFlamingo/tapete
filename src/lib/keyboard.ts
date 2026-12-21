/**
 * So the screen keyboard does not cover what is being typed (mobile plan, M2.3).
 *
 * In Android's webview the keyboard only shrinks the `visualViewport`: neither `100%` nor
 * `dvh` notice. So the viewport is measured and left on `<html>`:
 *
 * - `--visible-height`: the viewport height in px, which the shell uses for its height;
 * - `data-keyboard`: present while the keyboard is open (the bottom tab bar hides so as not to
 *   take up space).
 *
 * The calculation (`createKeyboardWatcher`) is pure and is tested without a screen.
 */

/** How much the viewport must have shrunk to say there is a keyboard, in px. */
export const KEYBOARD_THRESHOLD = 120;

export interface ViewportMeasurements {
	/** `window.innerWidth`. */
	width: number;
	/** `window.innerHeight`. */
	windowHeight: number;
	/** `visualViewport.height`. */
	visualHeight: number;
	/** `visualViewport.offsetTop`. */
	top: number;
	/** Whether a text field has focus (without it there can be no keyboard).
	 *  Without data, as if there were one. */
	editing?: boolean;
}

export interface ViewportState {
	isOpen: boolean;
	/** The height left in view, in px. */
	visibleHeight: number;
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
		const windowChanged = m.windowHeight !== lastWindowHeight && m.editing === false;
		if (m.width !== width || windowChanged) {
			width = m.width;
			lastWindowHeight = m.windowHeight;
			tallest = 0;
		}
		tallest = Math.max(tallest, m.windowHeight, m.visualHeight + m.top);
		const covered = tallest - (m.visualHeight + m.top);
		const isOpen = covered > KEYBOARD_THRESHOLD && m.editing !== false;
		return {
			isOpen: isOpen,
			// With the keyboard, from the top down to where it starts; without it, everything.
			visibleHeight: isOpen ? Math.max(0, m.visualHeight + m.top) : m.windowHeight,
		};
	};
}

/**
 * The fields brought into view when the keyboard comes up. Not a `textarea`: the card list's
 * grows with the text (without its own scroll) and the browser already brings the cursor into
 * view while typing; forcing the whole field would send it to the beginning.
 */
const FIELD = "input, [contenteditable='true']";

/** How long the window may keep resizing after the keyboard starts to close, in ms. */
const KEYBOARD_CLOSING_MS = 600;
/** What a dialog takes to grow back once the keyboard is gone (`use-visible-height.ts`), in ms. */
const REOPEN_MS = 250;
const OPEN_SELECT = '[data-slot="select-trigger"][data-state="open"]';

/** Hooks the viewport to `<html>`. Returns how to unhook it. */
export function hookKeyboard(): () => void {
	const viewport = typeof window === "undefined" ? undefined : window.visualViewport;
	if (!viewport) return () => {};
	const root = document.documentElement;
	const watcher = createKeyboardWatcher();
	let frame = 0;
	let wasOpen = false;
	let closedAt = Number.NEGATIVE_INFINITY;

	const measure = () => {
		frame = 0;
		const e = watcher({
			width: window.innerWidth,
			windowHeight: window.innerHeight,
			visualHeight: viewport.height,
			top: viewport.offsetTop,
			editing:
				document.activeElement instanceof HTMLElement &&
				document.activeElement.matches("input, textarea, select, [contenteditable='true']"),
		});
		root.style.setProperty("--visible-height", `${e.visibleHeight}px`);
		if (e.isOpen) root.dataset.keyboard = "";
		else delete root.dataset.keyboard;
		// When the keyboard opens, the field being typed into is brought into view, and keeps being
		// brought for half a second: React sets the dialogs' height (`use-visible-height.ts`) and it
		// shrinks with a ~200 ms transition; with only the first time, a field in a landscape dialog
		// (~150 dp in view) stayed under the keyboard.
		if (e.isOpen && !wasOpen) {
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
		if (wasOpen && !e.isOpen) closedAt = performance.now();
		wasOpen = e.isOpen;
	};
	const fetchNow = () => {
		if (frame === 0) frame = requestAnimationFrame(measure);
	};
	// Touching a dropdown while typing hides the keyboard, that resizes the window and Radix closes
	// a `Select` on any resize (it is placed only once): the first tap was always lost. It is opened
	// again when the room the keyboard leaves has settled. In capture, to see it before it closes.
	let reopening = 0;
	const reopenSelect = () => {
		if (!wasOpen && performance.now() - closedAt > KEYBOARD_CLOSING_MS) return;
		const trigger = document.querySelector<HTMLElement>(OPEN_SELECT);
		if (!trigger) return;
		window.clearTimeout(reopening);
		reopening = window.setTimeout(() => {
			if (trigger.isConnected && trigger.dataset.state === "closed") trigger.click();
		}, REOPEN_MS);
	};
	window.addEventListener("resize", reopenSelect, true);
	viewport.addEventListener("resize", fetchNow);
	viewport.addEventListener("scroll", fetchNow);
	window.addEventListener("orientationchange", fetchNow);
	measure();
	return () => {
		window.removeEventListener("resize", reopenSelect, true);
		window.clearTimeout(reopening);
		viewport.removeEventListener("resize", fetchNow);
		viewport.removeEventListener("scroll", fetchNow);
		window.removeEventListener("orientationchange", fetchNow);
		if (frame !== 0) cancelAnimationFrame(frame);
		root.style.removeProperty("--visible-height");
		delete root.dataset.keyboard;
	};
}
