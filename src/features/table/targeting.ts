import { toast } from "sonner";
import type { CardView } from "@/bindings/CardView";
import type { Endpoint } from "@/bindings/Endpoint";
import type { PlayerId } from "@/bindings/PlayerId";
import { useTable } from "@/stores/table-store";
import { perform } from "./actions";
import * as op from "./operations";
import { type TargetingMode, useScreen } from "./screen";
import { attacksTeammate } from "./teams";

type Translate = (text: string) => string;

/** Avisa si un ataque va contra un compañero de equipo y el fuego amigo está apagado. */
function warnFriendlyFire(
	from: CardView | undefined,
	against: PlayerId,
	t: Translate,
	mode: { flecha: "ataque" | "objetivo" },
) {
	const m = useTable.getState();
	if (mode.flecha !== "ataque" || !from) return;
	if (attacksTeammate(m.jugadores, m.variantes, from.controlador, against)) {
		toast.warning(t("Ese jugador es de tu equipo y el fuego amigo está apagado."));
	}
}

/**
 * Una flecha a `a` desde la carta del modo y, «en conjunto», desde las demás
 * elegidas (menos la que sea el propio objetivo). El motor solo sabe de flechas
 * sueltas: van una tras otra, en orden.
 */
async function addArrows(mode: Extract<TargetingMode, { tipo: "flecha" }>, a: Endpoint) {
	for (const from of [mode.de, ...(mode.con ?? [])]) {
		if (a.tipo === "carta" && a.id === from) continue;
		if (!(await perform({ que: "flecha", de: { tipo: "carta", id: from }, a, tipo: mode.flecha })))
			return;
	}
}

/**
 * Con el modo de elegir objetivo en marcha (adjuntar, flecha), esta carta es la
 * elegida: se hace lo que tocaba y el modo termina. Devuelve `false` si no hay
 * modo (la carta se pulsa como siempre). Sirve para las cartas de cualquier
 * mesa, también la que se mira en pequeño en una partida local.
 */
export function chooseCard(c: CardView, t: Translate): boolean {
	const screen = useScreen.getState();
	const mode = screen.modo;
	if (!mode) return false;
	screen.setModo(null);
	if (mode.tipo === "nota") {
		if (c.zona.tipo === "de" && c.zona.zona === "campo") {
			void perform({ que: "atarNota", id: mode.nota, carta: c.id });
		} else {
			toast.warning(t("Las notas solo se atan a cartas del campo."));
		}
	} else if (mode.tipo === "adjuntar" && mode.carta !== c.id) {
		void op.attach(mode.carta, c.id);
	} else if (mode.tipo === "flecha" && mode.de !== c.id) {
		warnFriendlyFire(useTable.getState().cartas[mode.de], c.controlador, t, mode);
		void addArrows(mode, { tipo: "carta", id: c.id });
	}
	return true;
}

/**
 * Con una flecha en marcha, el fantasma del solitario es el objetivo (su
 * marcador de vida). Devuelve `false` si no hay una flecha que poner.
 */
export function chooseGhost(_t: Translate, other: number | null = null): boolean {
	const screen = useScreen.getState();
	const mode = screen.modo;
	if (mode?.tipo !== "flecha") return false;
	screen.setModo(null);
	void addArrows(mode, other === null ? { tipo: "fantasma" } : { tipo: "otroFantasma", id: other });
	return true;
}

/**
 * Con una flecha en marcha, este jugador es el objetivo (pulsar su mesa).
 * Devuelve `false` si no hay una flecha que poner (adjuntar solo admite cartas).
 */
export function choosePlayer(player: PlayerId, t: Translate): boolean {
	const screen = useScreen.getState();
	const mode = screen.modo;
	if (mode?.tipo !== "flecha") return false;
	screen.setModo(null);
	warnFriendlyFire(useTable.getState().cartas[mode.de], player, t, mode);
	void addArrows(mode, { tipo: "jugador", id: player });
	return true;
}
