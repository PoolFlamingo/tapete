import { useLayoutEffect, useRef, useState } from "react";
import { useShallow } from "zustand/react/shallow";
import { Icon } from "@/components/icon";
import { useLang } from "@/components/language-provider";
import { ScrollArea } from "@/components/ui/scroll-area";
import { cn } from "@/lib/utils";
import { useNet } from "@/stores/net-store";
import { boardOf, NONE, useTable } from "@/stores/table-store";
import { useUi } from "@/stores/ui-store";
import { attackersOf } from "../arrow-logic";
import { useExitTransition } from "../exit-transition";
import { GHOST_ATTRIBUTE } from "../ghost-life";
import { LifeDeltaOf } from "../life-delta";
import { useScreen } from "../screen";
import { chooseGhost, choosePlayer } from "../targeting";
import { useFollowSetting, viewPlayer } from "../viewing";
import { ghostName, lifeOf } from "./life-logic";

/** The bar is remembered folded or open for as long as the app lasts (not across restarts). */
let savedCollapsed = false;

/**
 * **The mobile seat bar** (table plan, B5.10 and inventory §22): the color and
 * life of each player (and of the ghost, in solitaire); tapping one shows their
 * board. It folds into a single button. With "Focus the active player", the
 * table switches by itself to viewing the turn player on each turn. It is
 * screen-only: which board is viewed does not change the game.
 *
 * Mobile has no miniatures: with an arrow in progress, this bar is where the
 * target player is chosen. Tapping one marks them and the eye beside shows their
 * board, to aim at one of their cards. That is why it opens by itself even if
 * folded. Attaching and attaching a note only accept cards: tapping still
 * switches boards.
 */
export function SeatBar() {
	const { t } = useLang();
	const seats = useTable(useShallow((s) => s.seats));
	const players = useTable((s) => s.players);
	const viewing = useTable(boardOf);
	const me = useTable((s) => s.me);
	const active = useTable((s) => s.general?.turn.active ?? null);
	const first = useTable((s) => s.general?.turn.first ?? null);
	const ghost = useTable((s) => s.general?.ghost ?? null);
	const others = useTable((s) => s.general?.extraGhosts ?? NONE);
	const showGhost = useUi((s) => s.table.ghost) || ghost?.board != null;
	const folded = useUi((s) => s.table.ghostsFolded);
	const watched = useScreen((s) => s.watchedGhost);
	const [follow, setFollow] = useFollowSetting();
	const teams = useTable((s) => s.general?.teams);
	const online = useNet((s) => s.role !== null);
	const arrows = useTable((s) => s.general?.arrows ?? NONE);
	const cards = useTable((s) => s.cards);
	const isTargeting = useScreen((s) => s.mode?.kind === "arrow");
	const [collapsed, setCollapsed] = useState(savedCollapsed);
	const isOpen = !collapsed || isTargeting;
	// When folding, the bar shrinks towards its corner and leaves to the left while the
	// button grows in that same spot; when opening, the reverse.
	const panel = useExitTransition(isOpen);
	const button = useExitTransition(!isOpen);
	const hasGhost = ghost?.visible === true && showGhost;
	const shown = seats.length >= 2 || hasGhost;
	const bar = useRef<HTMLDivElement>(null);
	// The battlefield starts where the bar ends (`layoutBoard`). Not with the bar that a target
	// opens by itself, which is wider: the cards being aimed at would move.
	useLayoutEffect(() => {
		const el = bar.current;
		const { setSeatBarWidth } = useScreen.getState();
		if (!shown || collapsed || !el) setSeatBarWidth(0);
		else if (!isTargeting) setSeatBarWidth(el.offsetLeft + el.offsetWidth);
	}, [shown, collapsed, isTargeting]);
	useLayoutEffect(() => () => useScreen.getState().setSeatBarWidth(0), []);
	if (!shown) return null;

	const collapse = (on: boolean) => {
		savedCollapsed = on;
		setCollapsed(on);
	};
	const colorOf = (id: number) => {
		const j = players[id];
		const e = j?.team != null ? teams?.find((x) => x.id === j.team) : undefined;
		return e?.color || j?.color || "transparent";
	};

	const activeColor = active === null ? "transparent" : colorOf(active);
	const collapsedButton = button.mounted && (
		<button
			type="button"
			aria-label={t("Show the players")}
			onClick={() => collapse(false)}
			className={cn(
				"absolute top-12 left-1 z-[7000] flex size-10 origin-top-left items-center justify-center rounded-xl border border-white/10 bg-black/60 text-white shadow-lg backdrop-blur-md duration-200",
				button.animate && !button.exiting && "animate-in fade-in zoom-in-50",
				button.exiting && "pointer-events-none animate-out fade-out zoom-out-50 fill-mode-forwards",
			)}
			data-tutorial={isOpen ? undefined : "table-seats"}
		>
			<Icon icon="lucide:users" className="size-5" />
			<span
				className="absolute -top-1 -right-1 size-3 rounded-full ring-2 ring-black/60"
				style={{ background: activeColor }}
			/>
		</button>
	);
	if (!panel.mounted) return collapsedButton;

	return (
		<>
			{collapsedButton}
			<div
				ref={bar}
				// Up to the hand strip (the same calculation as `layoutBoard`): it does not cover it.
				style={{ bottom: "calc(min(220px, max(90px, 22%)) + 4px)" }}
				className={cn(
					"absolute top-12 left-1 z-[7000] flex origin-top-left flex-col gap-1 rounded-xl border border-white/10 bg-black/60 p-1 text-white shadow-lg backdrop-blur-md duration-200",
					isTargeting ? "w-[9.5rem]" : "w-[6.5rem]",
					panel.animate && !panel.exiting && "animate-in fade-in zoom-in-50 slide-in-from-left-8",
					panel.exiting &&
						"pointer-events-none animate-out fade-out zoom-out-50 slide-out-to-left-8 fill-mode-forwards",
				)}
				data-tutorial={isOpen ? "table-seats" : undefined}
			>
				<ScrollArea className="min-h-0 flex-1" viewportClassName="h-full">
					<div className="flex flex-col gap-1 p-0.5">
						{seats.map((id) => {
							const j = players[id];
							if (!j) return null;
							const attackers = attackersOf(arrows, cards, id);
							return (
								<div key={id} className="flex items-stretch gap-1">
									<button
										type="button"
										onClick={() => {
											if (!choosePlayer(id, t)) void viewPlayer(id);
										}}
										aria-pressed={viewing === id}
										// Dropping my creatures here attacks this player (`targeting.ts::attackTargetAt`).
										data-attack-player={id}
										className={cn(
											"flex min-h-11 min-w-0 flex-1 items-center gap-1.5 rounded-lg px-1.5 py-1 text-left text-xs",
											viewing === id && "bg-white/20",
											j.eliminated && "opacity-50",
											active === id && "ring-2 ring-primary",
											isTargeting && "bg-primary/30",
										)}
									>
										<span
											className="size-3 shrink-0 rounded-full"
											style={{ background: j.color, boxShadow: `0 0 0 2px ${colorOf(id)}` }}
										/>
										<span className="flex min-w-0 flex-1 flex-col leading-tight">
											<span className="truncate font-medium">
												{id === me && online ? t("{name} (you)", { name: j.name }) : j.name}
											</span>
											{/* Below the name, so as not to take room from it in this very narrow bar. */}
											<span className="relative flex items-center gap-0.5 text-white/70 tabular-nums">
												<LifeDeltaOf player={id} className="-top-3 right-auto left-0 mx-0" />
												{active === id && (
													<Icon
														icon="lucide:play"
														role="img"
														aria-label={t("Has the turn")}
														className="size-3 shrink-0 text-primary"
													/>
												)}
												{seats.length > 1 && first === id && (
													<Icon
														icon="lucide:flag"
														role="img"
														aria-label={t("First player")}
														className="mr-0.5 size-3 shrink-0"
													/>
												)}
												<Icon icon="game-icons:hearts" className="size-3" />
												{lifeOf(j, teams)}
												{attackers > 0 && (
													<span
														role="img"
														className="ml-auto flex items-center gap-0.5 rounded-sm bg-rose-600 px-1 font-semibold text-white"
														aria-label={t("Attacks on {name}: {count}", {
															name: j.name,
															count: attackers,
														})}
													>
														<Icon icon="game-icons:crossed-swords" className="size-3" />
														{attackers}
													</span>
												)}
											</span>
										</span>
									</button>
									{isTargeting && viewing !== id && (
										<button
											type="button"
											aria-label={t("See {name}'s board", { name: j.name })}
											onClick={() => void viewPlayer(id)}
											className="flex w-9 shrink-0 items-center justify-center rounded-lg bg-white/10"
										>
											<Icon icon="lucide:eye" className="size-4" />
										</button>
									)}
								</div>
							);
						})}
						{hasGhost &&
							ghost &&
							[ghost, ...others].map((f, i) => {
								const other = i === 0 ? null : i - 1;
								return (
									<button
										key={other ?? "first"}
										type="button"
										aria-label={ghostName(t, other, others.length)}
										onClick={() => {
											if (chooseGhost(t, other)) return;
											const screen = useScreen.getState();
											// One that fights: first its creatures; again, its life.
											if (f.board && (folded || watched !== i)) {
												screen.watchGhost(i);
												useUi.getState().setTableSettings({ ghostsFolded: false });
											} else screen.setLayer("life");
										}}
										data-attack-ghost={other === null ? "" : String(other)}
										// One whose side is not shown: the arrows from and to it end here.
										{...(f.board && !folded && watched !== i
											? { [GHOST_ATTRIBUTE]: other === null ? "" : String(other) }
											: {})}
										aria-pressed={f.board ? !folded && watched === i : undefined}
										className={cn(
											"flex min-h-11 items-center gap-1.5 rounded-lg px-1.5 py-1 text-left text-xs",
											f.board && !folded && watched === i && "bg-white/20",
										)}
									>
										<Icon icon="game-icons:ghost" className="size-3.5 shrink-0 opacity-80" />
										<span className="flex min-w-0 flex-1 flex-col leading-tight">
											{/* With several, the number: "Ghost 2" does not fit in this bar and would be cut off. */}
											<span className="truncate font-medium">
												{others.length > 0 ? i + 1 : t("Ghost")}
											</span>
											<span className="flex items-center gap-0.5 text-white/70 tabular-nums">
												<Icon icon="game-icons:hearts" className="size-3" />
												{f.life}
											</span>
										</span>
									</button>
								);
							})}
					</div>
				</ScrollArea>
				<div className="flex shrink-0 items-center justify-between gap-1">
					{seats.length > 1 && (
						<button
							type="button"
							aria-label={t("Follow the active player")}
							aria-pressed={follow}
							onClick={() => setFollow(!follow)}
							className={cn(
								"flex size-11 items-center justify-center rounded-lg",
								follow ? "bg-primary text-primary-foreground" : "bg-white/10",
							)}
						>
							<Icon icon="lucide:crosshair" className="size-5" />
						</button>
					)}
					<button
						type="button"
						aria-label={t("Fold the player bar")}
						onClick={() => collapse(true)}
						className="flex size-11 items-center justify-center rounded-lg bg-white/10"
					>
						<Icon icon="lucide:chevron-left" className="size-5" />
					</button>
				</div>
			</div>
		</>
	);
}
