/**
 * Android's “back” button (or gesture). Order:
 *
 * 1. If a Radix layer is open (dialog, menu, list), the top one is closed with an `Escape`:
 *    that is what Radix already understands.
 * 2. Otherwise, the last registered handler that handles it (the table panels, Design…):
 *    `registerBack`, the last registered goes first. One that cannot do anything returns
 *    `false` and passes to the next.
 * 3. If none, the default one (`setDefaultBack`): in the library, “press again to exit”.
 */
export type BackHandler = () => boolean | undefined;

export interface Environment {
	capaAbierta(): boolean;
	cerrarCapa(): void;
}

export function createBack(environment: Environment) {
	const stack: BackHandler[] = [];
	let fallbackAction: (() => void) | null = null;
	return {
		registrar(m: BackHandler) {
			stack.push(m);
			return () => {
				const i = stack.lastIndexOf(m);
				if (i >= 0) stack.splice(i, 1);
			};
		},
		fijarPorDefecto(f: (() => void) | null) {
			fallbackAction = f;
		},
		/** Handles a “back”. Returns who handled it. */
		atras(): "capa" | "manejador" | "defecto" | "nadie" {
			if (environment.capaAbierta()) {
				environment.cerrarCapa();
				return "capa";
			}
			for (let i = stack.length - 1; i >= 0; i--) {
				if (stack[i]?.() !== false) return "manejador";
			}
			if (fallbackAction) {
				fallbackAction();
				return "defecto";
			}
			return "nadie";
		},
	};
}

/** The open Radix layers (they have `data-state="open"`); a custom `role="dialog"` that is
 *  not from Radix —e.g. the sparring reaction, where `Escape` decides— does not count:
 *  “back” never makes a game decision. */
const LAYERS = ["dialog", "alertdialog", "menu", "listbox"]
	.map((r) => `[role="${r}"][data-state="open"]`)
	.join(", ");

const global = createBack({
	capaAbierta: () => typeof document !== "undefined" && !!document.querySelector(LAYERS),
	cerrarCapa: () => {
		// On the focused element (Radix leaves it inside the layer): that way the screen's
		// shortcuts, which check whether the key comes from a dialog or a menu, do not also do
		// their thing with the `Escape` (dropping the selection).
		const destination = document.activeElement ?? document;
		destination.dispatchEvent(
			new KeyboardEvent("keydown", { key: "Escape", bubbles: true, cancelable: true }),
		);
	},
});

export const registerBack = global.registrar;
export const setDefaultBack = global.fijarPorDefecto;
export const goBack = global.atras;

/** Hooks Android's “back” button to `goBack()`. Returns how to unhook it. */
export async function bindBack(): Promise<() => void> {
	const { onBackButtonPress } = await import("@tauri-apps/api/app");
	const listener = await onBackButtonPress(() => {
		goBack();
	});
	return () => {
		void listener.unregister();
	};
}
