import { useEffect } from "react";
import { toast } from "sonner";
import type { PlayerId } from "@/bindings/PlayerId";
import { standaloneTranslation } from "@/components/language-provider";
import { errorMessage } from "@/lib/errors";
import { call } from "@/lib/ipc";
import { useNet } from "@/stores/net-store";
import { boardOf, useTable } from "@/stores/table-store";
import { useUi } from "@/stores/ui-store";
import { useBoardLayout } from "./board-layout-selector";
import { forgetPositions } from "./flip";
import { nextToRespond, whoResponds } from "./privacy";
import { useScreen } from "./screen";
import { useMobileTable } from "./table-format";

/**
 * Una partida local de varios: más de un asiento y sin red. Aquí quien mira
 * es también quien juega, así que pasar a otro tablero es pasar a ser ese
 * jugador (con su mano a la vista).
 */
export function isLocalMultiplayer(): boolean {
	return useNet.getState().papel === null && useTable.getState().asientos.length > 1;
}

/**
 * Pasa a mirar el tablero de `id`. En una partida local de varios pide a Rust
 * que el que mira sea ese jugador (la vista entera llega por el canal); en
 * red solo cambia el tablero que se ve.
 */
export async function viewPlayer(id: PlayerId): Promise<void> {
	// Otro tablero: las cartas que salen no vienen de donde estaban en el anterior.
	forgetPositions();
	// Cambiar de jugador vuelve a tapar la mano de quien respondía.
	useScreen.getState().mostrarMano(null);
	if (!isLocalMultiplayer()) {
		useTable.getState().mirar(id);
		return;
	}
	try {
		await call("table_view_as", { player: id });
		useTable.setState({ mirando: null, seleccion: [] });
	} catch (e) {
		toast.error(errorMessage(e, standaloneTranslation));
	}
}

/**
 * Con «Seguir al jugador del turno», cada turno pasa a mirar al que juega, en
 * local y en red. Es un ajuste por formato: en el móvil («Enfocar al jugador
 * activo», `seguirTurnoLocal`) va encendido de fábrica porque solo se ve un
 * tablero; en escritorio (`seguirTurnoEscritorio`), apagado.
 */
export function useFollowTurn() {
	const spectator = useNet((s) => s.papel === "espectador");
	const { config } = useBoardLayout();
	// En el móvil se ve un tablero a la vez.
	const onMobile = config.modo === "movil";
	const follow = useUi((s) => (onMobile ? s.mesa.seguirTurnoLocal : s.mesa.seguirTurnoEscritorio));
	const active = useTable((s) => s.general?.turno.activo ?? null);
	// Quien solo mira, con un tablero grande y los demás en miniatura, ve el del turno.
	const inFocus = spectator && config.modo === "foco";
	useEffect(() => {
		if (inFocus && active !== null) useTable.getState().mirar(active);
	}, [inFocus, active]);
	useEffect(() => {
		if (!follow || active === null || useTable.getState().asientos.length < 2) return;
		if (isLocalMultiplayer()) {
			if (useTable.getState().yo !== active) void viewPlayer(active);
		} else if (boardOf(useTable.getState()) !== active) {
			void viewPlayer(active);
		}
	}, [follow, active]);
}

/** El ajuste de seguir al del turno que vale en esta pantalla, y cómo cambiarlo. */
export function useFollowSetting(): [boolean, (v: boolean) => void] {
	const onMobile = useMobileTable();
	const follow = useUi((s) => (onMobile ? s.mesa.seguirTurnoLocal : s.mesa.seguirTurnoEscritorio));
	const change = (v: boolean) =>
		useUi.getState().setMesa(onMobile ? { seguirTurnoLocal: v } : { seguirTurnoEscritorio: v });
	return [follow, change];
}

/**
 * **Responder** fuera de tu turno (un instantáneo, un contrahechizo): pasa a
 * mirar como `id`, con su mano tapada por la cortina hasta que lo decida. Sin
 * `id`, el siguiente que puede responder desde el turno.
 */
export async function respondAs(id?: PlayerId): Promise<void> {
	const m = useTable.getState();
	const who = id ?? whoResponds(m)[0];
	if (who === undefined) return;
	await viewPlayer(who);
}

/** Vuelve a mirar al jugador del turno (su mano, destapada, como siempre). */
export async function returnToTurn(): Promise<void> {
	const active = useTable.getState().general?.turno.activo;
	if (active !== undefined) await viewPlayer(active);
}

/** El atajo: pasa por quienes pueden responder y, tras el último, vuelve al del turno. */
export async function toggleResponse(): Promise<void> {
	if (!isLocalMultiplayer()) return;
	const m = useTable.getState();
	if (m.general?.mulligan != null) return;
	const who = nextToRespond(m);
	if (who !== null) await viewPlayer(who);
}
