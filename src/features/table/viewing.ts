import { useEffect } from "react";
import { toast } from "sonner";
import type { PlayerId } from "@/bindings/PlayerId";
import { standaloneTranslation } from "@/components/language-provider";
import { errorMessage } from "@/lib/errors";
import { call } from "@/lib/ipc";
import { useNet } from "@/stores/net-store";
import { boardOf, useTable } from "@/stores/table-store";
import { useUi } from "@/stores/ui-store";
import { useBoardLayout } from "./board-layout-selector";
import { forgetPositions } from "./flip";
import { nextToRespond, whoResponds } from "./privacy";
import { useScreen } from "./screen";
import { useMobileTable } from "./table-format";

/**
 * A local multiplayer game: more than one seat and no network. Here whoever is
 * viewing is also whoever plays, so moving to another board is becoming that
 * player (with their hand in view).
 */
export function isLocalMultiplayer(): boolean {
	return useNet.getState().role === null && useTable.getState().seats.length > 1;
}

/**
 * Switches to viewing `id`'s board. In a local multiplayer game it asks Rust for
 * the viewer to be that player (the whole view arrives through the channel);
 * over the network it only changes the board shown.
 */
export async function viewPlayer(id: PlayerId): Promise<void> {
	// Another board: the cards that appear do not come from where they were on the previous one.
	forgetPositions();
	// Switching players covers the responder's hand again.
	useScreen.getState().showHand(null);
	// The card being read goes away with its board, without the pointer leaving it.
	useTable.getState().setOver(null);
	if (!isLocalMultiplayer()) {
		useTable.getState().look(id);
		return;
	}
	try {
		await call("table_view_as", { player: id });
		useTable.setState({ watching: null, selection: [] });
	} catch (e) {
		toast.error(errorMessage(e, standaloneTranslation));
	}
}

/**
 * With "Follow the turn player", each turn switches to viewing whoever plays,
 * locally and over the network. It is a per-format setting: on mobile ("Focus
 * the active player", `followTurnLocal`) it is on by default because only one
 * board is visible; on desktop (`followTurnDesktop`), off.
 */
export function useFollowTurn() {
	const spectator = useNet((s) => s.role === "spectator");
	const { config } = useBoardLayout();
	// On mobile one board is visible at a time.
	const onMobile = config.mode === "mobile";
	const follow = useUi((s) => (onMobile ? s.table.followTurnLocal : s.table.followTurnDesktop));
	const active = useTable((s) => s.general?.turn.active ?? null);
	// A spectator, with one big board and the others as miniatures, sees the turn player's.
	const inFocus = spectator && config.mode === "focus";
	useEffect(() => {
		if (inFocus && active !== null) useTable.getState().look(active);
	}, [inFocus, active]);
	useEffect(() => {
		if (!follow || active === null || useTable.getState().seats.length < 2) return;
		if (isLocalMultiplayer()) {
			if (useTable.getState().me !== active) void viewPlayer(active);
		} else if (boardOf(useTable.getState()) !== active) {
			void viewPlayer(active);
		}
	}, [follow, active]);
}

/** The follow-the-turn-player setting that applies on this screen, and how to change it. */
export function useFollowSetting(): [boolean, (v: boolean) => void] {
	const onMobile = useMobileTable();
	const follow = useUi((s) => (onMobile ? s.table.followTurnLocal : s.table.followTurnDesktop));
	const change = (v: boolean) =>
		useUi.getState().setTableSettings(onMobile ? { followTurnLocal: v } : { followTurnDesktop: v });
	return [follow, change];
}

/**
 * **Responding** outside your turn (an instant, a counterspell): switches to
 * viewing as `id`, with their hand covered by the curtain until they decide.
 * Without `id`, the next one who can respond from the turn.
 */
export async function respondAs(id?: PlayerId): Promise<void> {
	const m = useTable.getState();
	const who = id ?? whoResponds(m)[0];
	if (who === undefined) return;
	await viewPlayer(who);
}

/** Goes back to viewing the turn player (their hand uncovered, as always). */
export async function returnToTurn(): Promise<void> {
	const active = useTable.getState().general?.turn.active;
	if (active !== undefined) await viewPlayer(active);
}

/** The shortcut: cycles through those who can respond and, after the last, returns to the turn. */
export async function toggleResponse(): Promise<void> {
	if (!isLocalMultiplayer()) return;
	const m = useTable.getState();
	if (m.general?.mulligan != null) return;
	const who = nextToRespond(m);
	if (who !== null) await viewPlayer(who);
}
