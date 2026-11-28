import { useFormFactor } from "@/lib/form-factor";
import { useTable } from "@/stores/table-store";
import { useUi, type View } from "@/stores/ui-store";

/**
 * **La mesa a pantalla completa en el móvil.** Con una partida abierta en la
 * pestaña «Jugar», el shell esconde la barra de arriba y la de pestañas de
 * abajo: la mesa ocupa toda la pantalla (en horizontal). `MesaScreen` y la
 * barra de la mesa leen esto para saber que tienen que enseñar su propio
 * botón de salir.
 */
export function useTableFullscreen(): boolean {
	const { tamano: size } = useFormFactor();
	const view = useUi((s) => s.vista);
	const active = useTable((s) => s.activa);
	return size === "movil" && view === "mesa" && active;
}

let previous: View = "deck";
let isBound = false;

/** Apunta la pantalla en la que se estaba antes de entrar en «Jugar». */
function rememberPrevious() {
	if (isBound) return;
	isBound = true;
	useUi.subscribe((s, before) => {
		if (s.vista !== before.vista && before.vista !== "mesa") previous = before.vista;
	});
}
rememberPrevious();

/**
 * Sale de la pestaña «Jugar» a la pantalla de la que se vino (Deck si no
 * se sabe). La partida **sigue abierta y guardada**: es como cambiar de
 * pestaña; para cerrarla está el botón de la barra de la mesa.
 */
export function leaveTable() {
	useUi.getState().setVista(previous === "mesa" ? "deck" : previous);
}
