import { useEffect, useRef } from "react";

/**
 * The open dialogs and what each knows about itself: whether it has a process in progress or
 * something typed and unsaved (the same it tells `DialogContent` with `ocupado` and
 * `cambiosSinGuardar`). Closing the app asks on behalf of all of them
 * (`lib/close-guard.ts`).
 *
 * Each dialog that needs it declares it —with `useCloseGuardState`, in the component that
 * renders its `DialogContent`— and not `DialogContent` itself: `components/ui/` is read-only
 * (inherited from judlex).
 */
export type DialogState = { inProgress: boolean; unsaved: boolean };

const openRegistry = new Set<() => DialogState>();

/** Records an open dialog; returns how to remove it when it closes. */
export function registerDialog(state: () => DialogState): () => void {
	openRegistry.add(state);
	return () => {
		openRegistry.delete(state);
	};
}

/** What the open dialogs say, combined. */
export function dialogsState(): DialogState {
	let running = false;
	let unsaved = false;
	for (const state of openRegistry) {
		const e = state();
		running ||= e.inProgress;
		unsaved ||= e.unsaved;
	}
	return { inProgress: running, unsaved: unsaved };
}

/**
 * Declares a dialog's state while mounted (its `Contenido` only exists while open). Call it
 * with the same thing you pass to `DialogContent`.
 */
export function useCloseGuardState(state: DialogState) {
	const current = useRef(state);
	current.current = state;
	useEffect(() => registerDialog(() => current.current), []);
}
