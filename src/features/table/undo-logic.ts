import type { Event } from "@/bindings/Event";
import type { PlayerId } from "@/bindings/PlayerId";

/** What undo skips over, like the engine (`log.rs::undoable`): talking, notes, looks and the pause. */
const NOT_UNDONE: ReadonlySet<string> = new Set([
	"chat",
	"quickNotice",
	"addNote",
	"editNote",
	"removeNote",
	"noteOnCard",
	"attachNote",
	"reminder",
	"changePlaymat",
	"pause",
]);

/** Whether undoing takes this line of the log away. */
export function isUndoable(ev: Event): boolean {
	if (ev.change.type === "restore") return false;
	return ev.change.type !== "action" || !NOT_UNDONE.has(ev.change.action.type);
}

/**
 * The lines of the log that offer «Undo to here»: on this device, all of them; online, mine from the
 * last thing somebody else did (the engine refuses to undo what is not mine).
 */
export function undoableLines(
	log: readonly Event[],
	me: PlayerId | null,
	online: boolean,
): ReadonlySet<number> {
	const out = new Set<number>();
	for (const ev of [...log].reverse()) {
		// Another game starts: nothing before it comes back.
		if (ev.change.type === "restore" && ev.change.undone === null) break;
		if (!isUndoable(ev)) continue;
		if (online && !(ev.actor.type === "player" && ev.actor.id === me)) break;
		out.add(Number(ev.seq));
	}
	return out;
}
