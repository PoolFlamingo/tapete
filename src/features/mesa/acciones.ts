import { toast } from "sonner";
import type { Action } from "@/bindings/Action";
import type { CardId } from "@/bindings/CardId";
import type { Destination } from "@/bindings/Destination";
import type { PlayerId } from "@/bindings/PlayerId";
import type { Pos } from "@/bindings/Pos";
import type { Position } from "@/bindings/Position";
import type { SharedZone } from "@/bindings/SharedZone";
import type { Zone } from "@/bindings/Zone";
import type { ZoneRef } from "@/bindings/ZoneRef";
import { paraTraducir, traduccionSuelta } from "@/components/language-provider";
import { esAppError, mensajeDeError } from "@/lib/errores";
import { call } from "@/lib/ipc";
import { useMesa } from "@/stores/mesa-store";
import { useRed } from "@/stores/red-store";
import { useRepeticion } from "@/stores/repeticion-store";
import { useVivo } from "@/stores/vivo-store";
import { usePantalla } from "./pantalla";

/**
 * **Mandar una acción a la mesa.** Rust la resuelve y la aplica; lo que
 * cambia llega después por el canal (`mesa-store`). Un rechazo sale como
 * aviso con su motivo.
 */
const SOLO_MIRA = paraTraducir("Estás mirando la partida: no puedes jugar.");
let ultimoAviso = 0;
function avisarQueSoloMira() {
	const ahora = Date.now();
	if (ahora - ultimoAviso < 4_000) return;
	ultimoAviso = ahora;
	toast.info(traduccionSuelta(SOLO_MIRA));
}

export async function hacer(accion: Action): Promise<boolean> {
	// Una repetición solo se mira: nada de lo que se toque llega a la partida.
	if (useRepeticion.getState().activa) return false;
	// Quien solo mira no juega (el anfitrión también lo rechazaría).
	if (useRed.getState().papel === "espectador") {
		avisarQueSoloMira();
		return false;
	}
	try {
		await call("table_action", { action: accion, asPlayer: null });
		return true;
	} catch (e) {
		// Lo soltado que no se movió vuelve a su sitio ya, sin esperar.
		useVivo.getState().olvidarSoltadas();
		usePantalla.getState().setArrastre(null);
		// Tocar lo que no es de uno no hace nada, sin aviso (la pantalla ya no lo
		// ofrece; esto cubre los atajos sobre una carta ajena).
		if (!esSinPermiso(e)) toast.error(mensajeDeError(e, traduccionSuelta));
		return false;
	}
}

/** Si un error es el rechazo por tocar lo de otro. */
function esSinPermiso(e: unknown): boolean {
	return esAppError(e) && e.code === "Rejected" && e.params.motivo === "SinPermiso";
}

export const sitio = {
	arriba: { tipo: "arriba" } as Position,
	abajo: { tipo: "abajo" } as Position,
	alAzar: { tipo: "alAzar" } as Position,
	barajar: { tipo: "barajarDentro" } as Position,
	indice: (n: number): Position => ({ tipo: "indice", valor: n }),
	xDesdeArriba: (n: number): Position => ({ tipo: "xDesdeArriba", valor: n }),
	campo: (p: Pos): Position => ({ tipo: "enCampo", valor: p }),
};

export function destino(
	zona: Zone,
	s: Position = sitio.arriba,
	jugador: PlayerId | null = null,
): Destination {
	return { zona: { tipo: "de", zona }, jugador, sitio: s };
}

export function destinoComun(zona: SharedZone, s: Position = sitio.arriba): Destination {
	return { zona: { tipo: "comun", zona }, jugador: null, sitio: s };
}

export function mover(cartas: CardId[], a: Destination, como: "lanzar" | "poner" | null = null) {
	return hacer({ que: "mover", cartas, a, como });
}

/** Varias cartas al campo de `jugador`, cada una en su punto (un solo evento). */
export function colocar(cartas: [CardId, Pos][], jugador: PlayerId | null) {
	return hacer({ que: "colocar", cartas, jugador });
}

export const zonaDe = (jugador: PlayerId, zona: Zone): ZoneRef => ({ tipo: "de", jugador, zona });
export const zonaComun = (zona: SharedZone): ZoneRef => ({ tipo: "comun", zona });

/**
 * Las cartas sobre las que actúa un menú o un atajo: la selección si la
 * carta está en ella; si no, solo esa carta.
 */
export function objetivo(id: CardId): CardId[] {
	const sel = useMesa.getState().seleccion;
	return sel.includes(id) ? sel : [id];
}
