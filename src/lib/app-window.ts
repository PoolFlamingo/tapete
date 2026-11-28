import { getCurrentWindow } from "@tauri-apps/api/window";
import { create } from "zustand";

/**
 * **The desktop window**: full screen with F11 from any screen and the custom controls
 * (minimise, exit, close) that the top bar shows when the system hides its own.
 *
 * The state is not assumed: it is read from the window. The window manager also leaves full
 * screen (a shortcut of its own, a double click) and `window-state` restores it on startup,
 * so it is read again on every resize (at most once per frame) and the controls appear once
 * the window is already the big one, not before.
 *
 * 🛑 Closing goes through `close()`, not `destroy()`: that way `ConfirmClose` handles it as
 * when pressing the system's X (save, ask).
 */
type State = {
	/** The window is full screen right now. */
	complete: boolean;
};

export const useAppWindow = create<State>(() => ({ complete: false }));

/** Asks the window whether it is full screen and records it. */
async function readStored(): Promise<void> {
	try {
		const isFullscreen = await getCurrentWindow().isFullscreen();
		if (isFullscreen !== useAppWindow.getState().complete)
			useAppWindow.setState({ complete: isFullscreen });
	} catch {
		/* outside Tauri or without permission: stays as it was */
	}
}

// Full-screen changes go one after another: with F11 pressed twice in a row, the second
// starts from what the first left.
let queue: Promise<void> = Promise.resolve();

/** Enters or leaves full screen (F11, the table's and the bar's buttons). */
export function toggleFullscreen(): Promise<void> {
	queue = queue.then(async () => {
		try {
			const v = getCurrentWindow();
			await v.setFullscreen(!(await v.isFullscreen()));
		} catch {
			/* without permission or outside Tauri */
		}
		await readStored();
	});
	return queue;
}

/** Minimises the window. */
export async function minimizeWindow(): Promise<void> {
	try {
		await getCurrentWindow().minimize();
	} catch {
		/* outside Tauri */
	}
}

/** Asks to close the window, like the system's X (`ConfirmClose` decides). */
export async function closeWindow(): Promise<void> {
	try {
		await getCurrentWindow().close();
	} catch {
		/* outside Tauri */
	}
}

/** Is it F11 alone, without modifiers? (With Ctrl or Alt it is something else.) */
export function isFullscreenKey(
	e: Pick<KeyboardEvent, "key" | "ctrlKey" | "altKey" | "metaKey" | "shiftKey">,
): boolean {
	return e.key === "F11" && !e.ctrlKey && !e.altKey && !e.metaKey && !e.shiftKey;
}

/**
 * macOS has its own full screen, with the system buttons that come down when the mouse nears
 * the edge: the app's are not drawn there.
 */
export function isMac(): boolean {
	return typeof navigator !== "undefined" && /Mac/i.test(navigator.userAgent);
}

let started = false;

/**
 * What runs only once, at desktop startup (`main.tsx`): read how the window was left, follow
 * its size changes and hook F11.
 *
 * The `keydown` goes in capture and on `window` since before mounting anything: no dialog,
 * field or table layer stops it, and it works with focus anywhere.
 */
export function initWindow(): void {
	if (started) return;
	started = true;
	void readStored();

	let pending = false;
	window.addEventListener("resize", () => {
		if (pending) return;
		pending = true;
		requestAnimationFrame(() => {
			pending = false;
			void readStored();
		});
	});

	window.addEventListener(
		"keydown",
		(e) => {
			if (e.key !== "F11") return;
			// Always cancelled: neither the webview nor the system does its own full screen on top.
			// Held down it does not repeat (it would flicker).
			e.preventDefault();
			if (e.repeat || !isFullscreenKey(e)) return;
			void toggleFullscreen();
		},
		true,
	);
}
