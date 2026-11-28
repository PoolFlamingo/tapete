import { listen } from "@tauri-apps/api/event";
import { saveNow } from "@/stores/deck-store";
import { useEditing } from "@/stores/editing-store";

/**
 * **Irse a segundo plano en Android no avisa antes de que el sistema congele o
 * mate la app**, y en móvil no hay «cerrar» ni pregunta. Así que al irse se
 * guarda ya todo lo que se tenga en pantalla: el deck y la carta que se está
 * diseñando. Rust guarda la partida (`src-tauri/src/ciclo.rs`).
 *
 * Se entera por `visibilitychange` (lo primero que llega, antes de que el JS
 * pueda quedarse parado) y, por si acaso, por el evento `ciclo://pausa` que
 * manda Rust al recibir `WindowEvent::Suspended`.
 */
export async function saveAll(): Promise<void> {
	await Promise.allSettled([saveNow(), useEditing.getState().pendiente?.guardar()]);
}

/** Engancha el guardado al irse. Devuelve cómo soltarlo. */
export function hookLifecycle(): () => void {
	const onChange = () => {
		if (document.visibilityState === "hidden") void saveAll();
	};
	document.addEventListener("visibilitychange", onChange);
	let unlisten: (() => void) | null = null;
	let excluded = false;
	void listen("ciclo://pausa", () => void saveAll()).then((f) => {
		if (excluded) f();
		else unlisten = f;
	});
	return () => {
		excluded = true;
		document.removeEventListener("visibilitychange", onChange);
		unlisten?.();
	};
}
