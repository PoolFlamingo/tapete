import { toast } from "sonner";
import type { ArrowKind } from "@/bindings/ArrowKind";
import type { CardView } from "@/bindings/CardView";
import type { Endpoint } from "@/bindings/Endpoint";
import type { PlayerId } from "@/bindings/PlayerId";
import { useTable } from "@/stores/table-store";
import { perform } from "./actions";
import { creaturesOf } from "./combat-logic";
import * as op from "./operations";
import { type TargetingMode, useScreen } from "./screen";
import { shouldEnterCombat } from "./steps";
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
async function addArrows(mode: Extract<TargetingMode, { kind: "arrow" }>, a: Endpoint) {
	// With phases on, attacking takes the marker to Combat (the attacker does not have to remember).
	if (mode.arrow === "attack" && shouldEnterCombat(useTable.getState())) {
		await op.setStep("combat");
	}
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
	if (mode.kind === "note") {
		if (c.zone.type === "owned" && c.zone.zone === "battlefield") {
			void perform({ type: "attachNote", id: mode.note, card: c.id });
		} else {
			toast.warning(t("Notes can only be pinned to battlefield cards."));
		}
	} else if (mode.kind === "attach" && mode.card !== c.id) {
		void op.attach(mode.card, c.id);
	} else if (mode.kind === "arrow" && mode.source !== c.id) {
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
	if (mode?.kind !== "arrow") return false;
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
	if (mode?.kind !== "arrow") return false;
	screen.setMode(null);
	warnFriendlyFire(useTable.getState().cards[mode.source], player, t, mode);
	void addArrows(mode, { type: "player", id: player });
	return true;
}

/**
 * **The attack in one gesture**: my creatures were dropped on a player (their miniature, their
 * life or their seat). One attack arrow goes from each, as if they had been drawn by hand.
 * Returns `false` if none of the dragged cards can attack (nothing was done).
 */
export function attackPlayer(ids: readonly number[], player: PlayerId, t: Translate): boolean {
	const m = useTable.getState();
	if (m.me === null) return false;
	const attackers = creaturesOf(ids, m.cards, m.me);
	const [first, ...rest] = attackers;
	if (first === undefined || player === m.me) return false;
	const mode = { kind: "arrow", source: first, arrow: "attack", others: rest } as const;
	warnFriendlyFire(m.cards[first], player, t, mode);
	void addArrows(mode, { type: "player", id: player });
	return true;
}

/** The player under a point that is the target of an attack (a miniature, a life, a seat), if any. */
export function attackTargetAt(x: number, y: number): PlayerId | null {
	for (const el of document.elementsFromPoint(x, y)) {
		const v = (el as HTMLElement).dataset?.attackPlayer ?? (el as HTMLElement).dataset?.lifeOf;
		if (v !== undefined && v !== "" && Number.isFinite(Number(v))) return Number(v);
	}
	return null;
}
