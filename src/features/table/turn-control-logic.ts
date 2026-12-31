import type { Action } from "@/bindings/Action";
import type { PlayerId } from "@/bindings/PlayerId";
import type { Table } from "@/stores/table-store";

/** What is needed to know who the screen plays as. */
type Seat = Pick<Table, "me"> & { general?: Table["general"]; watching?: PlayerId | null };

/** The board being looked at (`boardOf` of the store). */
const board = (m: Seat): PlayerId => m.watching ?? m.me ?? 0;

/**
 * **Controlling another player's turn** (Mindslaver, Emrakul, the Promised End;
 * `Action::ControlTurn`, catalogue v11). The engine decides: during that turn
 * the controller sees the player's hand and acts in their name
 * (`Action::PerPlayer`, which then admits any action) and, online, the
 * controlled player only talks or ends the control. Here, only who the screen
 * plays as.
 */

/** The player whose turn I control now: the active one, if its controller is me. */
export function controlledTurn(m: Seat): PlayerId | null {
	const turn = m.general?.turn;
	if (!turn || m.me === null || turn.controller == null) return null;
	return turn.controller === m.me && turn.active !== m.me ? turn.active : null;
}

/**
 * Who I play as: whoever's turn I control while I look at their board; otherwise
 * myself. What the screen offers (menus, dragging, their hand) follows this
 * seat, and `forControlledTurn` sends it in their name.
 */
export function actingSeat(m: Seat): PlayerId | null {
	const x = controlledTurn(m);
	return x !== null && board(m) === x ? x : m.me;
}

/** What is never done in the controlled player's name: it is the controller's own. */
const MINE: ReadonlySet<Action["type"]> = new Set<Action["type"]>([
	"chat",
	"quickNotice",
	"signal",
	"addNote",
	"editNote",
	"removeNote",
	"noteOnCard",
	"attachNote",
	"reminder",
	"changePlaymat",
	"pause",
	"undo",
	"redo",
	"restart",
	"finish",
	"concede",
	"eliminate",
	"perPlayer",
	"controlTurn",
	// The combat assistance: the defender confirms their own combat and marks effects as
	// themselves (whoever controls a turn does not defend in that player's name).
	"resolveCombat",
	"combatEffect",
]);

/**
 * The action as it is sent while I control someone's turn: in their name if I
 * am on their board (and passing the turn or moving its step, from anywhere);
 * otherwise as it is.
 */
export function forControlledTurn(m: Seat, action: Action): Action {
	const x = controlledTurn(m);
	if (x === null || MINE.has(action.type)) return action;
	const turnMatter = action.type === "passTurn" || action.type === "setStep";
	if (!turnMatter && board(m) !== x) return action;
	return { type: "perPlayer", player: x, action: action };
}

/**
 * Who may end a control (the controlled player or the controller; at a local
 * table, anyone): the same rule as the engine's.
 */
export function mayEndControl(
	m: Pick<Table, "me" | "options">,
	player: PlayerId,
	controller: PlayerId,
): boolean {
	if (m.me === null) return false;
	const closed =
		m.options?.othersBattlefieldProtected === true && m.options.everyoneTouchesEverything !== true;
	return !closed || m.me === player || m.me === controller;
}

/**
 * Whether my turn is being played by someone else online (Mindslaver, Emrakul):
 * then «Pass turn» is not offered to me, the engine would reject it. At a local
 * table nobody is blocked.
 */
export function turnTakenFromMe(
	m: Pick<Table, "me" | "options"> & { general?: Table["general"] },
): boolean {
	const turn = m.general?.turn;
	if (!turn || m.me === null || turn.active !== m.me) return false;
	const closed =
		m.options?.othersBattlefieldProtected === true && m.options.everyoneTouchesEverything !== true;
	return closed && turn.controller != null && turn.controller !== m.me;
}
