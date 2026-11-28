import type * as React from "react";
import { useCallback, useContext, useEffect, useState } from "react";
import { DialogExitContext } from "@/components/ui/dialog-exit";

/**
 * **A `<form>` for `action={…}` that does NOT let React reset it afterwards.**
 *
 * React 19 calls `form.reset()` when a form action finishes, and it does so after EVERY
 * action, also after one that caught its own error and showed it in a toast. With controlled
 * fields it would do no harm, but Radix's `Checkbox`, `Switch` and `RadioGroup` listen to the
 * form's `reset` and return their MOUNT value through `onCheckedChange`. Measured on the web
 * on 2026-10-09: a server error silently turned back on a switch that had been turned off,
 * and the retry sent what nobody chose.
 *
 * That is why the reset is cancelled, and React state remains the only source. A form that
 * really wants to be emptied empties its STATE, never the DOM.
 *
 * 🛑 **With a NATIVE listener on the document, in capture; not with `onResetCapture`.** React
 * calls `form.reset()` DURING the commit, with its own events disabled (`_enabled = false`
 * in `react-dom`), so a React handler does not find out (measured in JUDLEX with react-dom
 * 19.2.7). The document one in capture runs before any put on the form itself, such as
 * Radix's, and does not depend on the capture and bubble order at the target, which not all
 * engines resolve the same way.
 *
 * 🛑 Every `<form action>` is a `Form` (or a `DialogFormulario`, which uses it inside),
 * never a plain `<form>`.
 */
export function Form({
	ref,
	action,
	...props
}: Omit<React.ComponentProps<"form">, "action"> & {
	/**
	 * The action. Its second argument is the stop signal: it fires if, inside a dialog, the
	 * person leaves while it works and says yes (`DialogContent`). A multi-step action checks it
	 * between steps and, if it is active, neither goes on nor saves what was left.
	 */
	action?: (data: FormData, signal: AbortSignal) => void | Promise<void>;
}) {
	// 🛑 Inside a dialog, the action reports that it is working: that way leaving (Esc, the
	// backdrop, the X, “Cancel”) asks before cutting it off.
	const dialogExit = useContext(DialogExitContext);
	const submitAction = action
		? async (data: FormData) => {
				const control = new AbortController();
				const finish = dialogExit?.empezarProceso(() => control.abort());
				try {
					await action(data, control.signal);
				} finally {
					finish?.();
				}
			}
		: undefined;
	// In state and not in a ref: the form may mount inside a portal an instant after this
	// component (the same thing `DialogContent` does with `useFrameFocus`).
	const [form, setForm] = useState<HTMLFormElement | null>(null);
	useEffect(() => {
		if (!form) return;
		const cancel = (e: Event) => {
			if (e.target !== form) return;
			e.preventDefault();
			e.stopImmediatePropagation();
		};
		const doc = form.ownerDocument;
		doc.addEventListener("reset", cancel, true);
		return () => doc.removeEventListener("reset", cancel, true);
	}, [form]);
	const bind = useCallback(
		(n: HTMLFormElement | null) => {
			setForm(n);
			if (typeof ref === "function") ref(n);
			else if (ref) ref.current = n;
		},
		[ref],
	);
	// sin-formulario: this IS the `Form`; the plain `<form>` only lives here.
	return <form ref={bind} action={submitAction} {...props} />;
}
