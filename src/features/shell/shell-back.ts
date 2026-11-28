import { toast } from "sonner";
import { call } from "@/lib/ipc";
import { saveAll } from "@/lib/lifecycle";
import type { View } from "@/stores/ui-store";

/** How long the second “back” press has to exit, in ms. */
export const EXIT_WINDOW_MS = 2000;

/**
 * “Press again to exit”: the first press warns; the second, within `ventana` ms, exits. Pure
 * (clock, notice and exit are passed in) so it can be tested without a screen.
 */
export function createDoubleTapExit(options: {
	ahora: () => number;
	avisar: () => void;
	salir: () => void;
	ventana?: number;
}) {
	const windowMs = options.ventana ?? EXIT_WINDOW_MS;
	let latest: number | null = null;
	return () => {
		const now = options.ahora();
		if (latest !== null && now - latest <= windowMs) {
			latest = null;
			options.salir();
			return;
		}
		latest = now;
		options.avisar();
	};
}

/**
 * What “back” does when nothing is open (after closing the top layer and after each screen's
 * handlers): from Design it goes back to Deck; on any other screen, `null` (the default one's turn:
 * exit with a double tap).
 */
export function backDestination(view: View): View | null {
	return view === "disenar" ? "deck" : null;
}

/**
 * The app's default “back”: saves the deck and the card and exits the app (`app_exit`) on the
 * second press in a row. `text` is the already translated notice; `busy`, the reason (translated)
 * why it cannot exit right now, or `null`.
 */
export function defaultBackAction(
	text: () => string,
	busy: () => string | null = () => null,
): () => void {
	const doubleTap = createDoubleTapExit({
		ahora: () => Date.now(),
		avisar: () => {
			toast(text(), { duration: EXIT_WINDOW_MS });
		},
		salir: () => {
			// The same that closing on desktop saves; if something fails, it exits anyway.
			void saveAll().finally(() => void call("app_exit").catch(() => {}));
		},
	});
	// With a long job or an update downloading it does not exit: it says why.
	return () => {
		const reason = busy();
		if (reason) toast(reason);
		else doubleTap();
	};
}
