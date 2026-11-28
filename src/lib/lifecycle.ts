import { listen } from "@tauri-apps/api/event";
import { saveNow } from "@/stores/deck-store";
import { useEditing } from "@/stores/editing-store";

/**
 * **Going to the background on Android gives no warning before the system freezes or kills
 * the app**, and on a phone there is no “close” nor a question. So on leaving, everything on
 * screen is saved right away: the deck and the card being designed. Rust saves the game
 * (`src-tauri/src/lifecycle.rs`).
 *
 * It finds out through `visibilitychange` (the first thing to arrive, before JS can be left
 * stopped) and, just in case, through the `lifecycle://pause` event Rust sends on receiving
 * `WindowEvent::Suspended`.
 */
export async function saveAll(): Promise<void> {
	await Promise.allSettled([saveNow(), useEditing.getState().pending?.save()]);
}

/** Hooks saving on leaving. Returns how to unhook it. */
export function hookLifecycle(): () => void {
	const onChange = () => {
		if (document.visibilityState === "hidden") void saveAll();
	};
	document.addEventListener("visibilitychange", onChange);
	let unlisten: (() => void) | null = null;
	let excluded = false;
	void listen("lifecycle://pause", () => void saveAll()).then((f) => {
		if (excluded) f();
		else unlisten = f;
	});
	return () => {
		excluded = true;
		document.removeEventListener("visibilitychange", onChange);
		unlisten?.();
	};
}
