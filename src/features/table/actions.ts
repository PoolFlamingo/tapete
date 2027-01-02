import { toast } from "sonner";
import type { Action } from "@/bindings/Action";
import type { CardId } from "@/bindings/CardId";
import type { Destination } from "@/bindings/Destination";
import type { MoveStyle } from "@/bindings/MoveStyle";
import type { PlayerId } from "@/bindings/PlayerId";
import type { Pos } from "@/bindings/Pos";
import type { Position } from "@/bindings/Position";
import type { SharedZone } from "@/bindings/SharedZone";
import type { Zone } from "@/bindings/Zone";
import type { ZoneRef } from "@/bindings/ZoneRef";
import { markForTranslation, standaloneTranslation } from "@/components/language-provider";
import { errorMessage, isAppError, PAUSED } from "@/lib/errors";
import { call } from "@/lib/ipc";
import { useLive } from "@/stores/live-store";
import { useNet } from "@/stores/net-store";
import { useReplay } from "@/stores/replay-store";
import { useTable } from "@/stores/table-store";
import { blockedByPause, isPaused } from "./pause-logic";
import { withTheirPile } from "./piles";
import { useScreen } from "./screen";
import { forControlledTurn } from "./turn-control-logic";

/**
 * **Send an action to the table.** Rust resolves it and applies it; what
 * changes arrives later through the channel (`table-store`). A rejection comes
 * out as a notice with its reason.
 */
const VIEW_ONLY = markForTranslation("You're watching the game: you can't play.");
let lastWarning = 0;
function warnViewOnly() {
	const now = Date.now();
	if (now - lastWarning < 4_000) return;
	lastWarning = now;
	toast.info(standaloneTranslation(VIEW_ONLY));
}

/** Says that the game is paused: a single notice, however many times something is tried. */
function warnPaused() {
	toast.info(standaloneTranslation(PAUSED), { id: "table-paused" });
}

/** Whether the pause stops what counts taps before sending them (life): it says so at once. */
export function stoppedByPause(): boolean {
	if (!isPaused(useTable.getState().general)) return false;
	warnPaused();
	return true;
}

export async function perform(
	action: Action,
	/** Sent as it is even while I control someone's turn: what is explicitly mine. */
	asMyself = false,
): Promise<boolean> {
	// A replay is only watched: nothing touched reaches the game.
	if (useReplay.getState().isActive) return false;
	// Whoever is only watching does not play (the host would reject it too).
	if (useNet.getState().role === "spectator") {
		warnViewOnly();
		return false;
	}
	// Paused, nothing moves (the engine rejects it too).
	if (blockedByPause(useTable.getState().general, action)) {
		warnPaused();
		return false;
	}
	try {
		// While I control someone's turn (Mindslaver, Emrakul), what I do on their board is theirs.
		const sent = asMyself ? action : forControlledTurn(useTable.getState(), action);
		await call("table_action", { action: sent, asPlayer: null });
		return true;
	} catch (e) {
		// What was dropped without moving goes back to its place right away, without waiting.
		useLive.getState().forgetDropped();
		useScreen.getState().setDragging(null);
		// Touching what is not yours does nothing, without a notice (the screen no longer
		// offers it; this covers the shortcuts on someone else's card).
		if (!isNotPermitted(e)) toast.error(errorMessage(e, standaloneTranslation));
		return false;
	}
}

/** Whether an error is the rejection for touching someone else's things. */
function isNotPermitted(e: unknown): boolean {
	return isAppError(e) && e.code === "Rejected" && e.params.reason === "NotPermitted";
}

export const positions = {
	top: { type: "top" } as Position,
	bottom: { type: "bottom" } as Position,
	random: { type: "random" } as Position,
	shuffleIn: { type: "shuffleIn" } as Position,
	index: (n: number): Position => ({ type: "index", value: n }),
	xFromTop: (n: number): Position => ({ type: "xFromTop", value: n }),
	battlefield: (p: Pos): Position => ({ type: "onBattlefield", value: p }),
};

export function destination(
	zone: Zone,
	s: Position = positions.top,
	player: PlayerId | null = null,
): Destination {
	return { zone: { type: "owned", zone: zone }, player: player, position: s };
}

export function sharedDestination(zone: SharedZone, s: Position = positions.top): Destination {
	return { zone: { type: "common", zone: zone }, player: null, position: s };
}

export function moveCards(cards: CardId[], a: Destination, how: MoveStyle | null = null) {
	return perform({ type: "move", cards: cards, to: a, how: how });
}

/** Several cards to `player`'s battlefield, each at its point (a single event). */
export function place(cards: [CardId, Pos][], player: PlayerId | null) {
	return perform({ type: "place", cards: cards, player: player });
}

export const zoneOf = (player: PlayerId, zone: Zone): ZoneRef => ({
	type: "owned",
	player: player,
	zone: zone,
});
export const sharedZone = (zone: SharedZone): ZoneRef => ({ type: "common", zone: zone });

/**
 * The cards a menu or a shortcut acts on: the selection if the card is in it;
 * otherwise, just that card. With the tokens of their pile, if they are not alike.
 */
export function actionTargets(id: CardId): CardId[] {
	const m = useTable.getState();
	return withTheirPile(m, m.selection.includes(id) ? m.selection : [id]);
}
