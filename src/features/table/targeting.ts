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

/** Warns if an attack goes against a teammate and friendly fire is off. */
function warnFriendlyFire(
	from: CardView | undefined,
	against: PlayerId,
	t: Translate,
	mode: { flecha: "ataque" | "objetivo" },
) {
	const m = useTable.getState();
	if (mode.flecha !== "ataque" || !from) return;
	if (attacksTeammate(m.jugadores, m.variantes, from.controlador, against)) {
		toast.warning(t("That player is on your team and friendly fire is off."));
	}
}

/**
 * An arrow to `a` from the mode's card and, "together", from the other chosen
 * ones (except any that is the target itself). The engine only knows single
 * arrows: they go one after another, in order.
 */
async function addArrows(mode: Extract<TargetingMode, { tipo: "flecha" }>, a: Endpoint) {
	for (const from of [mode.de, ...(mode.con ?? [])]) {
		if (a.tipo === "carta" && a.id === from) continue;
		if (!(await perform({ que: "flecha", de: { tipo: "carta", id: from }, a, tipo: mode.flecha })))
			return;
	}
}

/**
 * With the target-choosing mode in progress (attach, arrow), this card is the
 * chosen one: what was due is done and the mode ends. Returns `false` if there
 * is no mode (the card is clicked as usual). It works for cards of any table,
 * also the one viewed small in a local game.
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
			toast.warning(t("Notes can only be pinned to battlefield cards."));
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
 * With an arrow in progress, the solitaire ghost is the target (its life
 * counter). Returns `false` if there is no arrow to place.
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
 * With an arrow in progress, this player is the target (clicking their table).
 * Returns `false` if there is no arrow to place (attach only accepts cards).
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
