import * as React from "react";

/**
 * What a dialog knows about how it is exited (see `DialogContent` in `dialog.tsx`). It lives
 * apart so that `Form` can use it without importing the dialog, which already imports `Form`.
 */
export interface DialogExit {
	/** A form or a component inside reports that it is starting a job, with how to stop it;
	 *  what it returns is called when it finishes.
	 *
	 *  🛑 In a ref and not with `useFormStatus`: measured in Chromium, `pending` is only `true`
	 *  in the renders of the action's transition; in any other one (the progress the action
	 *  itself paints after its first `await`) it goes back to `false`, and the dialog thought
	 *  nothing was in progress. */
	empezarProceso: (interrupt: () => void) => () => void;
	/** Is anything in progress or anything typed? */
	hayQuePreguntar: () => boolean;
	/** Asks if needed, and then `leave`. */
	pedirSalida: (leave: () => void) => void;
	/** Closes the dialog as the X would. */
	cerrar: () => void;
}

export const DialogExitContext = React.createContext<DialogExit | null>(null);

/**
 * A job in progress INSIDE a dialog that does not go through a form's action (a search, a
 * wait): while `active`, leaving the dialog asks first, and if the person says yes,
 * `interrupt` is called. Outside a dialog it does nothing. If the job is in the same
 * component that renders the `DialogContent`, it is declared with its `ocupado` prop.
 */
export function useDialogJob(active: boolean, interrupt?: () => void) {
	const dialogExit = React.useContext(DialogExitContext);
	const stop = React.useRef(interrupt);
	stop.current = interrupt;
	React.useEffect(() => {
		if (!active || !dialogExit) return;
		const finish = dialogExit.empezarProceso(() => stop.current?.());
		return () => {
			finish();
		};
	}, [active, dialogExit]);
}
