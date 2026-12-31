import type { Action } from "@/bindings/Action";
import type { ArrowKind } from "@/bindings/ArrowKind";
import type { CardId } from "@/bindings/CardId";
import type { ExileMode } from "@/bindings/ExileMode";
import type { PlayerId } from "@/bindings/PlayerId";
import type { Side } from "@/bindings/Side";
import type { TableStep } from "@/bindings/TableStep";
import type { Zone } from "@/bindings/Zone";
import { standaloneTranslation as t } from "@/components/language-provider";
import { useTable } from "@/stores/table-store";
import {
	actionTargets,
	destination,
	moveCards,
	perform,
	positions,
	sharedDestination,
} from "./actions";
import { useCombatLeft } from "./combat-deaths";
import { isAttackWaiting, questionBeforePass } from "./ghosts/attack";
import { playsTo, revealedTopCard } from "./library-top";
import { showsIt } from "./privacy";
import { useReminders } from "./reminder-store";
import { pendingForPass } from "./reminders";
import { askNumber, useScreen } from "./screen";
import { actingSeat } from "./turn-control-logic";

/**
 * **What is done with the cards**, in one place: the menus, keyboard shortcuts
 * and dragging call these functions. Each one acts on the selection if the card
 * is in it (`actionTargets`).
 */

const card = (id: CardId) => useTable.getState().cards[id];
const me = () => useTable.getState().me ?? 0;

export function tap(id: CardId) {
	const ids = actionTargets(id);
	const tapped = !card(id)?.tapped;
	return perform({ type: "tap", cards: ids, tapped: tapped });
}

export function turnFaceDown(id: CardId) {
	const c = card(id);
	if (!c) return;
	if (c.zone.type === "owned" && c.zone.zone === "hand") {
		return perform({ type: "playFaceDown", card: id, pos: null });
	}
	return perform({ type: "faceDown", cards: actionTargets(id), value: !c.faceDown });
}

export function transform(id: CardId) {
	return perform({ type: "switchFace", card: id });
}

export function plusOne(id: CardId, delta: number) {
	return perform({ type: "counter", cards: actionTargets(id), kind: "+1/+1", delta });
}

export function moveToZone(id: CardId, zone: Zone, s = positions.top) {
	const ids = zone === "command" ? actionTargets(id).filter(fitsInCommand) : actionTargets(id);
	if (ids.length === 0) return Promise.resolve(false);
	return moveCards(ids, destination(zone, s));
}

/**
 * Whether a card can go to the command zone: anything but a land (no land is a
 * commander or a companion). The engine rejects it too; here it is left out of
 * the menu, the selection and a drop on that zone.
 */
export function fitsInCommand(id: CardId): boolean {
	const info = card(id)?.origin?.info;
	return !info?.isLand || info.isCommander;
}

export function putOnStack(id: CardId) {
	return moveCards(actionTargets(id), sharedDestination("stack"));
}

export function exileFaceDown(id: CardId) {
	const ids = actionTargets(id);
	void moveCards(ids, destination("exile")).then((ok) => {
		if (ok) void perform({ type: "faceDown", cards: ids, value: true });
	});
}

export function shuffleIn(id: CardId) {
	return moveCards(actionTargets(id), destination("library", positions.shuffleIn));
}

export function moveToPosition(id: CardId) {
	askNumber(t("At what position from the top?"), 3, (n) =>
		moveCards(actionTargets(id), destination("library", positions.xFromTop(n))),
	);
}

export function highlight(id: CardId, color: number | null) {
	return perform({ type: "highlight", cards: actionTargets(id), color });
}

export function toggleHighlight(id: CardId) {
	return highlight(id, card(id)?.highlighted == null ? 0 : null);
}

export function copyToken(id: CardId) {
	return perform({ type: "tokenCopy", cards: actionTargets(id) });
}

export function phaseOut(id: CardId) {
	return perform({ type: "phaseOut", cards: actionTargets(id), value: !card(id)?.phasedOut });
}

export function doesNotUntap(id: CardId) {
	return perform({
		type: "doesNotUntap",
		cards: actionTargets(id),
		value: !card(id)?.doesNotUntap,
	});
}

export function detach(id: CardId) {
	return perform({ type: "attach", card: id, to: null });
}

export function startAttaching(id: CardId) {
	useScreen.getState().setMode({ kind: "attach", card: id });
}

/**
 * Attaches `id` to `a`. What its text gives to whoever carries it is offered by
 * `useOfferWatcher` (`linked/offers.tsx`).
 */
export function attach(id: CardId, a: CardId) {
	return perform({ type: "attach", card: id, to: a });
}

/** Shows these cards (the clicked one and its selection) to everyone, or only to one player. */
export function show(id: CardId, a?: PlayerId) {
	const ids = actionTargets(id);
	return a === undefined
		? perform({ type: "showEveryone", cards: ids })
		: perform({ type: "revealTo", cards: ids, to: [a] });
}

/** Covers them again. */
export function stopShowing(id: CardId) {
	return perform({ type: "stopShowing", cards: actionTargets(id) });
}

/** The shortcut: shows it to everyone, or covers it if already shown. */
export function toggleShown(id: CardId) {
	const c = card(id);
	// Only yours (the engine rejects the rest): what someone else shows you is not passed on or covered.
	if (!c || !showsIt(useTable.getState(), c)) return;
	return c.revealed ? stopShowing(id) : show(id);
}

/** Gives control of these cards (with what they carry) to another player. */
export function giveControl(ids: CardId[], a: PlayerId) {
	return perform({ type: "giveControl", cards: ids, to: a });
}

/** Takes control of what another controls, forever or until end of turn. */
export function takeControl(ids: CardId[], untilEndOfTurn = false) {
	return perform({ type: "takeControl", cards: ids, untilEndOfTurn: untilEndOfTurn });
}

export function arrow(
	id: CardId,
	kind: ArrowKind = "attack",
	/** With several chosen, have them all attack the same target (otherwise, just this one). */
	asGroup = false,
) {
	const together = asGroup ? actionTargets(id).filter((x) => x !== id) : [];
	useScreen.getState().setMode({
		kind: "arrow",
		source: id,
		arrow: kind,
		...(together.length > 0 && { others: together }),
	});
}

export function inspect(id: CardId) {
	useTable.getState().inspect(id);
}

export function abilityOnStack(id: CardId) {
	useScreen.getState().open({
		kind: "text",
		title: t("Ability on the stack"),
		max: 200,
		run: (text) => perform({ type: "abilityOnStack", card: id, text: text }),
	});
}

export function takeFromPile(id: CardId, n = 1) {
	return perform({ type: "takeFromPile", pile: id, n });
}

export function pileUp(id: CardId) {
	const ids = actionTargets(id);
	if (ids.length < 2) return;
	// The clicked one, the base.
	return perform({ type: "pile", cards: [id, ...ids.filter((x) => x !== id)] });
}

// ── Library ──

/**
 * The player does it in their own zones or, if they are another player's, **on
 * their behalf** (`porJugador`: make them draw, mill, shuffle, exile their
 * graveyard…), as if they did it. At a table each one can do whatever they want.
 */
export function performFor(player: PlayerId | null | undefined, action: Action) {
	if (player == null) return perform(action);
	// Mine by name: as myself, even on the board of someone whose turn I control.
	if (player === me()) return perform(action, true);
	return perform({ type: "perPlayer", player: player, action: action });
}

export function drawCards(n = 1, from?: PlayerId) {
	return performFor(from, { type: "draw", n });
}

export function mill(n = 1, from?: PlayerId) {
	return performFor(from, { type: "mill", n });
}

export function exileFromTop(mode: ExileMode, n = 1, from?: PlayerId) {
	return performFor(from, { type: "exileFromTop", n, mode: mode });
}

/** Looks at `from`'s library (by default, your own; someone else's, Gonti, Lantern…). */
export function look(
	mode: "look" | "scry" | "surveil",
	start: Side = "top",
	from: PlayerId = me(),
) {
	const title =
		mode === "scry"
			? t("Scry how many")
			: mode === "surveil"
				? t("Surveil how many")
				: start === "top"
					? t("Look at how many from the top")
					: t("Look at how many from the bottom");
	askNumber(title, 1, (n) => lookAt(mode, start, from, n));
}

/** Looks at so many cards, without asking how many. */
export function lookAt(mode: "look" | "scry" | "surveil", start: Side, from: PlayerId, n: number) {
	void perform({ type: "look", from: from, n, fromSide: start }).then((ok) => {
		if (ok) useScreen.getState().open({ kind: "look", source: from, n, from: start, mode: mode });
	});
}

/** Plays a card from wherever it is: a land to my battlefield, the rest to the stack. */
export function play(id: CardId) {
	const m = useTable.getState();
	const to = playsTo(m.cards[id]?.origin?.info);
	return moveCards(
		[id],
		to === "stack"
			? sharedDestination("stack")
			: destination("battlefield", positions.top, actingSeat(m) ?? 0),
	);
}

/**
 * Plays the top card of my library («You may cast spells from the top of your library»). If it is
 * face up on the table, at once; otherwise it is looked at first, and played from there: nobody
 * plays a card without knowing which one it is.
 */
export function playTop(from: PlayerId = me()) {
	const top = revealedTopCard(useTable.getState(), from);
	if (top) void play(top.id);
	else lookAt("look", "top", from, 1);
}

/** Searches `from`'s library (someone else's: Bribery, Praetor's Grasp…). */
export function search(filter: "all" | "land" = "all", from: PlayerId = me()) {
	void perform({ type: "search", from: from }).then((ok) => {
		if (ok) useScreen.getState().open({ kind: "search", source: from, filter: filter });
	});
}

export function shuffle(from?: PlayerId) {
	return performFor(from, { type: "shuffle" });
}

export function untapAll(from?: PlayerId) {
	return performFor(from, { type: "untapAll" });
}

/** Looks (or stops looking) at another player's hand. */
export function lookAtHand(from: PlayerId, on = true) {
	return perform({ type: "lookAtHand", from: from, value: on });
}

/** Proliferate: +1 to each kind of counter these cards and players already have. */
export function proliferate(cards: CardId[], players: PlayerId[]) {
	return perform({ type: "proliferate", cards: cards, players: players });
}

/** Moves the phases indicator (only the active player; it blocks nothing). */
export function setStep(step: TableStep) {
	return perform({ type: "setStep", step: step });
}

/**
 * Passes the turn. If I have end-of-turn reminders that have not been shown this turn they go
 * first (once: the next «Pass turn», or «Pass anyway», passes).
 */
export async function passTurn(): Promise<boolean> {
	const m = useTable.getState();
	const turn = m.general?.turn.number ?? 0;
	const pending = pendingForPass(m.general?.notes, m.me, useReminders.getState().shown, turn);
	// With the ghosts' attack on the table the turn has already ended: this pass starts mine.
	if (pending.length > 0 && !isAttackWaiting(m.general)) {
		useReminders.getState().raise(pending, turn, true);
		return false;
	}
	return passAfterReminders();
}

/**
 * Passes the turn without looking at the reminders. With ghosts that fight, what a combat left
 * undecided is asked first (`PassQuestionDialog`).
 */
export async function passAfterReminders(): Promise<boolean> {
	const question = questionBeforePass(useTable.getState(), useCombatLeft.getState().dismissed);
	if (question) {
		useCombatLeft.setState({ question });
		return false;
	}
	return passTurnNow();
}

/** Passes the turn without asking anything. */
export function passTurnNow() {
	return perform({ type: "passTurn" });
}

export function undo() {
	return perform({ type: "undo", until: null });
}

export function redo() {
	return perform({ type: "redo" });
}
