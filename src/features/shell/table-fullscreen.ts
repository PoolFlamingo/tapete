import { useFormFactor } from "@/lib/form-factor";
import { useTable } from "@/stores/table-store";
import { useUi, type View } from "@/stores/ui-store";

/**
 * **The table in full screen on mobile.** With a game open on the “Play” tab, the shell hides the
 * top bar and the bottom tab bar: the table takes the whole screen (in landscape). `TableScreen`
 * and the table bar read this to know they have to show their own exit button.
 */
export function useTableFullscreen(): boolean {
	const { tamano: size } = useFormFactor();
	const view = useUi((s) => s.vista);
	const active = useTable((s) => s.activa);
	return size === "movil" && view === "mesa" && active;
}

let previous: View = "deck";
let isBound = false;

/** Notes down the screen you were on before entering “Play”. */
function rememberPrevious() {
	if (isBound) return;
	isBound = true;
	useUi.subscribe((s, before) => {
		if (s.vista !== before.vista && before.vista !== "mesa") previous = before.vista;
	});
}
rememberPrevious();

/**
 * Leaves the “Play” tab for the screen you came from (Deck if unknown). The game **stays open and
 * saved**: it is like switching tabs; to close it there is the button on the table bar.
 */
export function leaveTable() {
	useUi.getState().setVista(previous === "mesa" ? "deck" : previous);
}
