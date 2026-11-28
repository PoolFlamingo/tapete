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
import { markForTranslation, standaloneTranslation } from "@/components/language-provider";
import { errorMessage, isAppError } from "@/lib/errors";
import { call } from "@/lib/ipc";
import { useLive } from "@/stores/live-store";
import { useNet } from "@/stores/net-store";
import { useReplay } from "@/stores/replay-store";
import { useTable } from "@/stores/table-store";
import { useScreen } from "./screen";

/**
 * **Mandar una acción a la mesa.** Rust la resuelve y la aplica; lo que
 * cambia llega después por el canal (`mesa-store`). Un rechazo sale como
 * aviso con su motivo.
 */
const VIEW_ONLY = markForTranslation("Estás mirando la partida: no puedes jugar.");
let lastWarning = 0;
function warnViewOnly() {
	const now = Date.now();
	if (now - lastWarning < 4_000) return;
	lastWarning = now;
	toast.info(standaloneTranslation(VIEW_ONLY));
}

export async function perform(action: Action): Promise<boolean> {
	// Una repetición solo se mira: nada de lo que se toque llega a la partida.
	if (useReplay.getState().activa) return false;
	// Quien solo mira no juega (el anfitrión también lo rechazaría).
	if (useNet.getState().papel === "espectador") {
		warnViewOnly();
		return false;
	}
	try {
		await call("table_action", { action: action, asPlayer: null });
		return true;
	} catch (e) {
		// Lo soltado que no se movió vuelve a su sitio ya, sin esperar.
		useLive.getState().olvidarSoltadas();
		useScreen.getState().setArrastre(null);
		// Tocar lo que no es de uno no hace nada, sin aviso (la pantalla ya no lo
		// ofrece; esto cubre los atajos sobre una carta ajena).
		if (!isNotPermitted(e)) toast.error(errorMessage(e, standaloneTranslation));
		return false;
	}
}

/** Si un error es el rechazo por tocar lo de otro. */
function isNotPermitted(e: unknown): boolean {
	return isAppError(e) && e.code === "Rejected" && e.params.motivo === "SinPermiso";
}

export const positions = {
	arriba: { tipo: "arriba" } as Position,
	abajo: { tipo: "abajo" } as Position,
	alAzar: { tipo: "alAzar" } as Position,
	barajar: { tipo: "barajarDentro" } as Position,
	indice: (n: number): Position => ({ tipo: "indice", valor: n }),
	xDesdeArriba: (n: number): Position => ({ tipo: "xDesdeArriba", valor: n }),
	campo: (p: Pos): Position => ({ tipo: "enCampo", valor: p }),
};

export function destination(
	zone: Zone,
	s: Position = positions.arriba,
	player: PlayerId | null = null,
): Destination {
	return { zona: { tipo: "de", zona: zone }, jugador: player, sitio: s };
}

export function sharedDestination(zone: SharedZone, s: Position = positions.arriba): Destination {
	return { zona: { tipo: "comun", zona: zone }, jugador: null, sitio: s };
}

export function moveCards(cards: CardId[], a: Destination, how: "lanzar" | "poner" | null = null) {
	return perform({ que: "mover", cartas: cards, a, como: how });
}

/** Varias cartas al campo de `jugador`, cada una en su punto (un solo evento). */
export function place(cards: [CardId, Pos][], player: PlayerId | null) {
	return perform({ que: "colocar", cartas: cards, jugador: player });
}

export const zoneOf = (player: PlayerId, zone: Zone): ZoneRef => ({
	tipo: "de",
	jugador: player,
	zona: zone,
});
export const sharedZone = (zone: SharedZone): ZoneRef => ({ tipo: "comun", zona: zone });

/**
 * Las cartas sobre las que actúa un menú o un atajo: la selección si la
 * carta está en ella; si no, solo esa carta.
 */
export function actionTargets(id: CardId): CardId[] {
	const sel = useTable.getState().seleccion;
	return sel.includes(id) ? sel : [id];
}
