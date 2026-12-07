import type { Note } from "@/bindings/Note";
import type { PlayerId } from "@/bindings/PlayerId";
import type { ReminderMoment } from "@/bindings/ReminderMoment";
import type { TableStep } from "@/bindings/TableStep";
import { markForTranslation } from "@/components/language-provider";
import type { Table } from "@/stores/table-store";
import { currentStep } from "./steps";

/**
 * **Reminders** (screen only). The engine keeps a private note attached to a card with the moment
 * of the turn the author chose (`Note.reminder`); deciding *when* it goes off is the screen's job,
 * and this file is that decision, pure and tested: it compares two snapshots of the table and says
 * which moments have just started for me.
 *
 * - `turnStart`: a turn of mine started (`startKey`: each turn start counts once, so undoing and
 *   switching the viewed player in a local game do not repeat it or lose it).
 * - `attack`: with phases, the marker reaches Combat; without them, I declare an attack.
 * - `turnEnd`: with phases, the marker reaches the End step; always, a notice before passing the
 *   turn (`pendingForPass`), so it also works without phases.
 */
export const MOMENTS: readonly ReminderMoment[] = ["turnStart", "attack", "turnEnd"];

export const MOMENT_NAMES: Record<ReminderMoment, string> = {
	turnStart: markForTranslation("At the start of my turn"),
	attack: markForTranslation("When I attack"),
	turnEnd: markForTranslation("At the end of my turn"),
};

/** What the decision looks at. */
export type Snapshot = {
	turn: number;
	/** Who has the turn. */
	active: PlayerId | null;
	/** The marker, if the game has phases. */
	step: TableStep | null;
	phases: boolean;
	/** How many attack arrows of mine are on the table. */
	attacks: number;
	/** When the turn started (host time): it tells apart two starts of the same turn number. */
	since: string;
};

type Source = Pick<Table, "general" | "variants" | "me">;

export function snapshotOf(m: Source): Snapshot {
	const g = m.general;
	return {
		turn: g?.turn.number ?? 0,
		active: g ? g.turn.active : null,
		step: currentStep(m),
		phases: m.variants?.steps === true,
		attacks: g ? g.arrows.filter((a) => a.kind === "attack" && a.ofPlayer === m.me).length : 0,
		since: g ? String(g.turn.sinceMs) : "",
	};
}

/**
 * Which turn start this is (`null` before the first turn). The same key means the same start:
 * undoing back to it does not repeat it, and passing the turn again is a new one.
 */
export function startKey(s: Snapshot): string | null {
	return s.turn > 0 && s.active !== null ? `${s.turn}:${s.since}:${s.active}` : null;
}

/** Whether a turn of mine starts now that had not been counted (`started` holds those counted). */
export function turnStarts(
	next: Snapshot,
	me: PlayerId | null,
	started: ReadonlySet<string>,
): boolean {
	const key = startKey(next);
	return key !== null && me !== null && next.active === me && !started.has(key);
}

/**
 * The moments within the turn (attack, end) that have just started for `me` between two
 * snapshots of the same turn. The start of the turn goes apart (`turnStarts`).
 */
export function momentsEntered(
	prev: Snapshot | null,
	next: Snapshot,
	me: PlayerId | null,
): ReminderMoment[] {
	if (prev === null || me === null || next.turn === 0 || next.active !== me) return [];
	const out: ReminderMoment[] = [];
	const sameTurn = next.turn === prev.turn && next.since === prev.since;
	if (next.phases) {
		if (sameTurn && next.step === "combat" && prev.step !== "combat") out.push("attack");
		if (sameTurn && next.step === "end" && prev.step !== "end") out.push("turnEnd");
	} else if (sameTurn && next.attacks > prev.attacks) {
		out.push("attack");
	}
	return out;
}

/** My reminders for a moment. */
export function remindersFor(
	notes: readonly Note[] | undefined,
	me: PlayerId | null,
	moment: ReminderMoment,
): Note[] {
	if (me === null) return [];
	return (notes ?? []).filter((n) => n.author === me && n.reminder === moment);
}

/**
 * The end-of-turn reminders that have not been shown this turn, to warn before passing it.
 * `shown` holds the ids already shown on this `turn`, so that passing anyway is not stopped twice.
 */
export function pendingForPass(
	notes: readonly Note[] | undefined,
	me: PlayerId | null,
	shown: { turn: number; ids: ReadonlySet<number> },
	turn: number,
): Note[] {
	return remindersFor(notes, me, "turnEnd").filter(
		(n) => shown.turn !== turn || !shown.ids.has(n.id),
	);
}
