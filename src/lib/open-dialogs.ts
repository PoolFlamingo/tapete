import { useEffect, useRef } from "react";

/**
 * Los diálogos que hay abiertos y lo que cada uno sabe de sí mismo: si tiene
 * un proceso en curso o algo escrito sin guardar (lo mismo que le dice a
 * `DialogContent` con `ocupado` y `cambiosSinGuardar`). Cerrar la app pregunta
 * por todos ellos (`lib/cierre.ts`).
 *
 * Lo declara cada diálogo que lo necesita —con `useEstadoParaCerrar`, en el
 * componente que pinta su `DialogContent`— y no el propio `DialogContent`:
 * `components/ui/` es de solo lectura (heredado de judlex).
 */
export type DialogState = { enCurso: boolean; sinGuardar: boolean };

const openRegistry = new Set<() => DialogState>();

/** Apunta un diálogo abierto; devuelve cómo quitarlo al cerrarse. */
export function registerDialog(state: () => DialogState): () => void {
	openRegistry.add(state);
	return () => {
		openRegistry.delete(state);
	};
}

/** Lo que dicen los diálogos abiertos, juntado. */
export function dialogsState(): DialogState {
	let running = false;
	let unsaved = false;
	for (const state of openRegistry) {
		const e = state();
		running ||= e.enCurso;
		unsaved ||= e.sinGuardar;
	}
	return { enCurso: running, sinGuardar: unsaved };
}

/**
 * Declara el estado de un diálogo mientras está montado (su `Contenido` solo
 * existe abierto). Llámalo con lo mismo que pasas a `DialogContent`.
 */
export function useCloseGuardState(state: DialogState) {
	const current = useRef(state);
	current.current = state;
	useEffect(() => registerDialog(() => current.current), []);
}
