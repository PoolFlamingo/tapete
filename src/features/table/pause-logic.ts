import type { Action } from "@/bindings/Action";
import type { GeneralView } from "@/bindings/GeneralView";

/**
 * **What still works with the game paused**, like the engine's `Action::goes_on_paused`: resuming,
 * talking, notes, the playmat, putting away a library that was being searched, and leaving, ending
 * or restarting the game. Not one card moves, and undo and redo wait too.
 */
const GOES_ON: ReadonlySet<Action["type"]> = new Set<Action["type"]>([
	"pause",
	"chat",
	"quickNotice",
	"addNote",
	"editNote",
	"removeNote",
	"noteOnCard",
	"attachNote",
	"reminder",
	"changePlaymat",
	"stopLooking",
	"concede",
	"finish",
	"restart",
]);

type Pausable = Pick<GeneralView, "paused" | "end"> | null;

/** Whether the game is stopped now (once it has ended there is no pause). */
export function isPaused(general: Pausable): boolean {
	return general?.paused === true && general.end === null;
}

export function blockedByPause(general: Pausable, action: Action): boolean {
	if (!isPaused(general)) return false;
	if (action.type === "perPlayer") return blockedByPause(general, action.action);
	return !GOES_ON.has(action.type);
}
