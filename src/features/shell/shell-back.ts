import { toast } from "sonner";
import { call } from "@/lib/ipc";
import { saveAll } from "@/lib/lifecycle";
import type { View } from "@/stores/ui-store";

/** Lo que tiene la segunda pulsación de «atrás» para salir, en ms. */
export const EXIT_WINDOW_MS = 2000;

/**
 * «Pulsa otra vez para salir»: la primera pulsación avisa; la segunda, dentro
 * de `ventana` ms, sale. Pura (reloj, aviso y salida se pasan) para probarla
 * sin pantalla.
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
 * Qué hace «atrás» cuando no hay nada abierto (después de cerrar la capa de
 * arriba y de los manejadores de cada pantalla): desde Diseñar vuelve a Deck;
 * en cualquier otra pantalla, `null` (le toca el de por defecto, salir con
 * doble toque).
 */
export function backDestination(view: View): View | null {
	return view === "disenar" ? "deck" : null;
}

/**
 * El «atrás» de por defecto de la app: guarda el deck y la carta y sale de la
 * app (`app_exit`) a la segunda pulsación seguida. `texto` es el aviso ya
 * traducido; `ocupado`, el motivo (traducido) por el que ahora no se puede
 * salir, o `null`.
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
			// Lo mismo que guarda el cierre de escritorio; si algo falla, se sale igual.
			void saveAll().finally(() => void call("app_exit").catch(() => {}));
		},
	});
	// Con un trabajo largo o una actualización bajando no se sale: se dice por qué.
	return () => {
		const reason = busy();
		if (reason) toast(reason);
		else doubleTap();
	};
}
