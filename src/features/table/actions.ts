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
 * **Send an action to the table.** Rust resolves it and applies it; what
 * changes arrives later through the channel (`table-store`). A rejection comes
 * out as a notice with its reason.
 */
const VIEW_ONLY = markForTranslation("You're watching the game: you can't play.");
let lastWarning = 0;
function warnViewOnly() {
	const now = Date.now();
	if (now - lastWarning < 4_000) return;
	lastWarning = now;
	toast.info(standaloneTranslation(VIEW_ONLY));
}

export async function perform(action: Action): Promise<boolean> {
	// A replay is only watched: nothing touched reaches the game.
	if (useReplay.getState().activa) return false;
	// Whoever is only watching does not play (the host would reject it too).
	if (useNet.getState().papel === "espectador") {
		warnViewOnly();
		return false;
	}
	try {
		await call("table_action", { action: action, asPlayer: null });
		return true;
	} catch (e) {
		// What was dropped without moving goes back to its place right away, without waiting.
		useLive.getState().olvidarSoltadas();
		useScreen.getState().setArrastre(null);
		// Touching what is not yours does nothing, without a notice (the screen no longer
		// offers it; this covers the shortcuts on someone else's card).
		if (!isNotPermitted(e)) toast.error(errorMessage(e, standaloneTranslation));
		return false;
	}
}

/** Whether an error is the rejection for touching someone else's things. */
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

/** Several cards to `player`'s battlefield, each at its point (a single event). */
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
 * The cards a menu or a shortcut acts on: the selection if the card is in it;
 * otherwise, just that card.
 */
export function actionTargets(id: CardId): CardId[] {
	const sel = useTable.getState().seleccion;
	return sel.includes(id) ? sel : [id];
}
