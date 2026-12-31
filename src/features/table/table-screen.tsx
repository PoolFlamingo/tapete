import { useEffect, useRef, useState } from "react";
import { ConfirmDialog } from "@/components/confirm";
import { useLang } from "@/components/language-provider";
import { registerBack } from "@/lib/back";
import { call } from "@/lib/ipc";
import { openDeck } from "@/stores/deck-store";
import { useNet } from "@/stores/net-store";
import { useReplay } from "@/stores/replay-store";
import { useTable } from "@/stores/table-store";
import { useUi } from "@/stores/ui-store";
import { perform } from "./actions";
import { Boards } from "./boards";
import { FloatingChatBubbles, useCommunicationShortcuts } from "./chat";
import { CombatPanel } from "./combat-panel";
import { isSubscribed, leave, save, subscribe } from "./connection";
import { DamageSourcePrompt } from "./damage-source";
import { Eliminations } from "./death";
import { TableDialogs } from "./dialogs";
import { DiceLayer } from "./dice/layer";
import { useDivingWatcher } from "./diving-ui";
import { hasHover } from "./enlarge";
import { TableEntry } from "./entry";
import { useExitTransition } from "./exit-transition";
import { FpsWatcher } from "./fps";
import { GameOver } from "./game-over";
import { createClickAfterMenuFilter } from "./gestures";
import { PassQuestionDialog } from "./ghosts/attack-panel";
import { GhostsNotice, GhostsOut } from "./ghosts/ghosts-notice";
import { LargeView } from "./large-view";
import { useOfferWatcher } from "./linked/offers";
import { usePurgeLive } from "./live/ghosts";
import { SidePanel } from "./log-panel";
import { LooseView } from "./loose-view";
import { MissedPill } from "./missed-pill";
import { PassTurnButton, RotateNotice } from "./mobile/controls";
import { FullHand } from "./mobile/full-hand";
import { LifeScreen } from "./mobile/life-screen";
import { SeatBar } from "./mobile/seat-bar";
import { Mulligan } from "./mulligan";
import { Absentees } from "./net/absentees";
import { listenRejoin, refreshNet } from "./net/net-connection";
import { BoardSelector, ConnectionNotice } from "./net/net-status";
import { useUpToDateOriginals } from "./originals";
import { PausedNotice } from "./paused-notice";
import { ReminderToasts, useReminderWatcher } from "./reminder-ui";
import { leaveReplay, ReplayBar } from "./replay";
import { Roulette } from "./roulette/roulette";
import { preloadSamples } from "./samples";
import { useScreen } from "./screen";
import { GhostPreview } from "./sparring/ghost-preview";
import { PendingReaction } from "./sparring/reaction";
import { BarTab, TableBar } from "./table-bar";
import { useMobileTable } from "./table-format";
import { TurnNotice } from "./turn";
import { useFollowTurn } from "./viewing";
import { WaitPrompt } from "./wait-prompt";

/**
 * **The "Play" tab**: the entry (choose deck and options) or, with a game open,
 * the table. On leaving the tab the game stays open (and is saved); on return,
 * it is resumed as it was.
 */
export function TableScreen() {
	const isActive = useTable((s) => s.isActive);
	const [checked, setChecked] = useState(false);
	const [deckIds, setDeckIds] = useState<string[]>([]);

	// The sound samples are loaded on opening the tab, not on the first hit.
	useEffect(() => {
		try {
			preloadSamples();
		} catch {
			// Without an audio device there are no samples and the synthesized one plays.
		}
	}, []);

	useEffect(() => {
		let alive = true;
		void refreshNet();
		void listenRejoin();
		call("table_state")
			.then(async (e) => {
				setDeckIds(e.deckIds);
				if (e.open && !useTable.getState().isActive && !isSubscribed()) await subscribe();
			})
			.catch(() => {})
			.finally(() => alive && setChecked(true));
		return () => {
			alive = false;
			void save();
		};
	}, []);

	if (!checked) return null;
	return (
		<>
			{isActive ? <TableContent deckIds={deckIds} /> : <TableEntry />}
			<Roulette />
		</>
	);
}

function TableContent({ deckIds }: { deckIds: string[] }) {
	const { t } = useLang();
	const netRole = useNet((s) => s.role);
	const replaying = useReplay((s) => s.isActive !== null);
	useUpToDateOriginals();
	usePurgeLive();
	useFollowTurn();
	useCommunicationShortcuts();
	const onMobile = useMobileTable();
	useReminderWatcher();
	useOfferWatcher();
	useDivingWatcher();
	const barHidden = useUi((s) => s.table.barHidden);
	// When hiding it, the bar goes up and out the top while the tab comes down; when showing it, the reverse.
	const bar = useExitTransition(!barHidden);
	const tab = useExitTransition(barHidden);
	const [askLeave, setAskLeave] = useState(false);
	const [askRestart, setAskRestart] = useState(false);
	const [askEdit, setAskEdit] = useState(false);
	// As host: whether on leaving the game continues with another player.
	const [canHandOver, setCanHandOver] = useState(false);
	// The game's decks, by seat (the state was read before starting and may come empty).
	const [ids, setIds] = useState(deckIds);
	useEffect(() => {
		if (deckIds.length > 0) return setIds(deckIds);
		void call("table_state").then((e) => setIds(e.deckIds));
	}, [deckIds]);
	// The deck of whoever is playing now (to edit it and for its playmat).
	const seats = useTable((s) => s.seats);
	const realMe = useTable((s) => s.me);
	// Over the network only your own is known (the others' arrive empty): my seat's.
	const deckId2 = ids[Math.max(0, seats.indexOf(realMe ?? -1))] || ids[0] || null;

	// Android's "back" button: what is on top (dialogs, menus, the hand, life, the
	// log) is closed by `lib/back.ts` on its own, being Radix layers; before leaving,
	// what is being read or chosen is removed, and finally it asks whether to leave the
	// game (it stays saved), like the bar button.
	const leaveOnBack = () => {
		if (replaying) return void leaveReplay();
		if (netRole === "host") {
			call("net_state")
				.then((e) => setCanHandOver(e.canHandOver))
				.catch(() => setCanHandOver(false));
		}
		setAskLeave(true);
	};
	const leaveRef = useRef(leaveOnBack);
	leaveRef.current = leaveOnBack;
	useEffect(
		() =>
			registerBack(() => {
				const m = useTable.getState();
				if (m.over !== null) {
					m.setOver(null);
					return true;
				}
				const p = useScreen.getState();
				if (p.loose !== null) {
					p.setLoose(null);
					return true;
				}
				if (p.ghost !== null) {
					p.setGhost(null);
					return true;
				}
				if (p.mode) {
					p.setMode(null);
					return true;
				}
				leaveRef.current();
				return true;
			}),
		[],
	);

	// Holding the finger on something that also does something when tapped opens its menu; the
	// click arriving on release is unwanted (it would draw a card, switch boards…).
	useEffect(() => {
		const filter = createClickAfterMenuFilter();
		// With the mouse there is no click after a right click: only the finger's is filtered.
		let byTouch = false;
		const handleMenu = () => {
			if (!byTouch) return;
			filter.menu();
			// The card being read enlarged would cover the menu.
			useTable.getState().setOver(null);
			useScreen.getState().setGhost(null);
		};
		const onDown = (e: PointerEvent) => {
			byTouch = !hasHover(e.pointerType);
			filter.download();
		};
		const handleClick = (e: MouseEvent) => {
			if (!filter.click()) return;
			e.stopPropagation();
			e.preventDefault();
		};
		// touch: it only listens for when a menu appears (right click or long press) to discard the release click.
		window.addEventListener("contextmenu", handleMenu, true);
		window.addEventListener("pointerdown", onDown, true);
		window.addEventListener("click", handleClick, true);
		return () => {
			window.removeEventListener("contextmenu", handleMenu, true);
			window.removeEventListener("pointerdown", onDown, true);
			window.removeEventListener("click", handleClick, true);
		};
	}, []);

	const editDeck = async () => {
		if (!deckId2) return;
		await save();
		await openDeck(deckId2);
		useUi.getState().setView("deck");
	};

	return (
		<div className="relative isolate size-full overflow-hidden bg-black">
			<Boards deckIds={ids} />
			{replaying ? (
				<ReplayBar />
			) : (
				<>
					{bar.mounted && (
						<TableBar
							className={topAnimation(bar)}
							onExit={() => {
								if (netRole === "host") {
									call("net_state")
										.then((e) => setCanHandOver(e.canHandOver))
										.catch(() => setCanHandOver(false));
								}
								setAskLeave(true);
							}}
							onEditDeck={() => setAskEdit(true)}
							onRestart={() => setAskRestart(true)}
						/>
					)}
					{tab.mounted && <BarTab className={topAnimation(tab)} />}
				</>
			)}
			<BoardSelector />
			{onMobile && !replaying && (
				<>
					<SeatBar />
					<PassTurnButton />
					<FullHand />
					<LifeScreen />
				</>
			)}
			{onMobile && <RotateNotice />}
			<ConnectionNotice />
			{!replaying && <Absentees />}
			<DiceLayer />
			{!replaying && <PendingReaction />}
			<FloatingChatBubbles />
			<SidePanel />
			<LargeView />
			<LooseView />
			<GhostPreview />
			{!replaying && (
				<>
					<TurnNotice />
					<GhostsNotice />
					<GhostsOut />
					<PassQuestionDialog />
					<ReminderToasts />
					<MissedPill />
					<PausedNotice />
					<CombatPanel />
					<WaitPrompt />
					<Mulligan />
					<DamageSourcePrompt />
					<Eliminations />
					<GameOver />
				</>
			)}
			<TableDialogs deckId={deckId2} />
			<FpsWatcher />
			{netRole ? (
				<ConfirmDialog
					isOpen={askLeave}
					onClose={() => setAskLeave(false)}
					title={t("Leave the game?")}
					description={
						netRole === "host"
							? canHandOver
								? t("You're the host: the game carries on with another player.")
								: t("You're the host: the game closes for everyone.")
							: t("The others keep playing without you.")
					}
					action={t("Exit")}
					destructive
					onConfirm={() => void leave(false)}
				/>
			) : (
				<ConfirmDialog
					isOpen={askLeave}
					onClose={() => setAskLeave(false)}
					title={t("Leave the table?")}
					description={t("You can save the game to continue later, or end it.")}
					action={t("End it")}
					destructive
					onConfirm={() => void leave(false)}
					alternativeAction={{
						text: t("Save it for later"),
						onClick: async () => {
							await leave(true);
							return true;
						},
					}}
				/>
			)}
			<ConfirmDialog
				isOpen={askRestart}
				onClose={() => setAskRestart(false)}
				title={t("Start another game?")}
				description={t("Same deck and a new hand. The current game will be lost.")}
				action={t("Another game")}
				onConfirm={() => void perform({ type: "restart" })}
			/>
			<ConfirmDialog
				isOpen={askEdit}
				onClose={() => setAskEdit(false)}
				title={t("Edit this deck?")}
				description={t("The game stays saved: resume it when you go back to “Play”.")}
				action={t("Edit the deck")}
				onConfirm={() => void editDeck()}
			/>
		</div>
	);
}

/** Entering from above downward and leaving upward, for the bar and its tab. */
function topAnimation(e: ReturnType<typeof useExitTransition>): string {
	if (e.exiting) {
		return "pointer-events-none animate-out fade-out slide-out-to-top-[150%] fill-mode-forwards duration-200";
	}
	return e.animate ? "animate-in fade-in slide-in-from-top-[150%] duration-200" : "";
}
