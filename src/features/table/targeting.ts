import { toast } from "sonner";
import type { ArrowKind } from "@/bindings/ArrowKind";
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
	mode: { arrow: ArrowKind },
) {
	const m = useTable.getState();
	if (mode.arrow !== "attack" || !from) return;
	if (attacksTeammate(m.players, m.variants, from.controller, against)) {
		toast.warning(t("That player is on your team and friendly fire is off."));
	}
}

/**
 * An arrow to `a` from the mode's card and, "together", from the other chosen
 * ones (except any that is the target itself). The engine only knows single
 * arrows: they go one after another, in order.
 */
async function addArrows(mode: Extract<TargetingMode, { kind: "flecha" }>, a: Endpoint) {
	for (const from of [mode.source, ...(mode.others ?? [])]) {
		if (a.type === "card" && a.id === from) continue;
		if (
			!(await perform({ type: "arrow", from: { type: "card", id: from }, to: a, kind: mode.arrow }))
		)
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
	const mode = screen.mode;
	if (!mode) return false;
	screen.setMode(null);
	if (mode.kind === "nota") {
		if (c.zone.type === "owned" && c.zone.zone === "battlefield") {
			void perform({ type: "attachNote", id: mode.note, card: c.id });
		} else {
			toast.warning(t("Notes can only be pinned to battlefield cards."));
		}
	} else if (mode.kind === "adjuntar" && mode.card !== c.id) {
		void op.attach(mode.card, c.id);
	} else if (mode.kind === "flecha" && mode.source !== c.id) {
		warnFriendlyFire(useTable.getState().cards[mode.source], c.controller, t, mode);
		void addArrows(mode, { type: "card", id: c.id });
	}
	return true;
}

/**
 * With an arrow in progress, the solitaire ghost is the target (its life
 * counter). Returns `false` if there is no arrow to place.
 */
export function chooseGhost(_t: Translate, other: number | null = null): boolean {
	const screen = useScreen.getState();
	const mode = screen.mode;
	if (mode?.kind !== "flecha") return false;
	screen.setMode(null);
	void addArrows(mode, other === null ? { type: "ghost" } : { type: "otherGhost", id: other });
	return true;
}

/**
 * With an arrow in progress, this player is the target (clicking their table).
 * Returns `false` if there is no arrow to place (attach only accepts cards).
 */
export function choosePlayer(player: PlayerId, t: Translate): boolean {
	const screen = useScreen.getState();
	const mode = screen.mode;
	if (mode?.kind !== "flecha") return false;
	screen.setMode(null);
	warnFriendlyFire(useTable.getState().cards[mode.source], player, t, mode);
	void addArrows(mode, { type: "player", id: player });
	return true;
}
