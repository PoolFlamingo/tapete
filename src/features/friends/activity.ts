import { call } from "@/lib/ipc";

/** How often, at most, Rust is told that the app is being used. */
const EVERY_MS = 30_000;

const SIGNS = ["pointerdown", "pointermove", "keydown", "wheel"] as const;

/**
 * Tells Rust that the person is using the app, at most every 30 s; it counts the time without use
 * and shows them as away (`friends/presence.rs`). Returns how to stop.
 */
export function watchActivity(): () => void {
	let last = 0;
	let x = Number.NaN;
	let y = Number.NaN;
	const onSign = (e: Event) => {
		if (e.type === "pointermove" && e instanceof MouseEvent) {
			// WebKit repeats the move, with the mouse still, when what is under it changes.
			if (e.screenX === x && e.screenY === y) return;
			x = e.screenX;
			y = e.screenY;
		}
		const now = Date.now();
		if (now - last < EVERY_MS) return;
		last = now;
		void call("friends_activity").catch(() => {});
	};
	for (const s of SIGNS) window.addEventListener(s, onSign, { capture: true, passive: true });
	return () => {
		for (const s of SIGNS) window.removeEventListener(s, onSign, { capture: true });
	};
}
