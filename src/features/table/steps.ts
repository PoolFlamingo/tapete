import type { TableStep } from "@/bindings/TableStep";
import type { Table } from "@/stores/table-store";

/**
 * **The steps of the turn** (the optional «Phases» indicator). Pure logic: the engine only keeps
 * the marker (`Turn.step`, started at `beginning` each turn) and the screen decides what it
 * means, so everything that reads it goes through here.
 */
export const STEPS: readonly TableStep[] = ["beginning", "main1", "combat", "main2", "end"];

type StepState = Pick<Table, "general" | "variants" | "me">;

/**
 * The step the table is at, or `null` if there is no indicator: the game was created without
 * phases, it has not started (mulligan, turn 0) or it is over.
 */
export function currentStep(m: StepState): TableStep | null {
	const g = m.general;
	if (!m.variants?.steps || !g || g.end != null || g.mulligan != null || g.turn.number === 0) {
		return null;
	}
	return g.turn.step ?? "beginning";
}

/** Only whoever has the turn moves the marker (the viewed player, in a local game). */
export function canMoveStep(m: StepState): boolean {
	const g = m.general;
	return currentStep(m) !== null && g !== null && m.me !== null && g.turn.active === m.me;
}

/** The step after this one (`null` at the end of the turn). */
export function nextStep(step: TableStep): TableStep | null {
	return STEPS[STEPS.indexOf(step) + 1] ?? null;
}

/**
 * Declaring an attack moves the marker to Combat if the active player is still before it. From
 * the second main phase or the end step it stays where it is (an extra combat is up to the player).
 */
export function shouldEnterCombat(m: StepState): boolean {
	const step = currentStep(m);
	return canMoveStep(m) && (step === "beginning" || step === "main1");
}
