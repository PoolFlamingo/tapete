import { useEffect, useState } from "react";
import { useShallow } from "zustand/react/shallow";
import type { Turn } from "@/bindings/Turn";
import { Icon } from "@/components/icon";
import { useLang } from "@/components/language-provider";
import { DropdownMenuToggleItem } from "@/components/menu-toggle";
import { TapHelp } from "@/components/tap-help";
import { Button } from "@/components/ui/button";
import {
	DropdownMenu,
	DropdownMenuContent,
	DropdownMenuItem,
	DropdownMenuSeparator,
	DropdownMenuShortcut,
	DropdownMenuTrigger,
} from "@/components/ui/dropdown-menu";
import { WithTooltip } from "@/components/ui/with-tooltip";
import { toggleFullscreen } from "@/lib/app-window";
import { useFormFactor } from "@/lib/form-factor";
import { useIsMobile } from "@/lib/platform";
import { cn } from "@/lib/utils";
import { useChat } from "@/stores/chat-store";
import { useNet } from "@/stores/net-store";
import { boardOf, useTable } from "@/stores/table-store";
import { useUi } from "@/stores/ui-store";
import { perform } from "./actions";
import { BoardLayoutSelector } from "./board-layout-selector";
import * as op from "./operations";
import { RespondButton } from "./respond";
import { useScreen } from "./screen";
import { SparringButton } from "./sparring/button";
import { useMobileTable } from "./table-format";
import { AttackChip, StepStrip, TurnChip } from "./turn";
import { TurnControlChip } from "./turn-control";
import { useFollowSetting } from "./viewing";
import { WaitingChip } from "./waiting-chip";

/** Minutes and seconds since `start` (ms). */
export function stopwatch(start: number, now: number): string {
	const s = Math.max(0, Math.floor((now - start) / 1000));
	const m = Math.floor(s / 60);
	return `${m}:${String(s % 60).padStart(2, "0")}`;
}

/** How long the turn has lasted, without what the game has been paused: then it stands still. */
export function turnClock(
	turn: Pick<Turn, "sinceMs" | "pausedAt" | "pausedMs">,
	now: number,
): string {
	return stopwatch(turn.sinceMs + (turn.pausedMs ?? 0), turn.pausedAt ?? now);
}

function ControlButton({
	help,
	onClick,
	children,
	isActive: active,
	disabled: isDisabled,
	insignia: badge,
	className,
}: {
	help: string;
	onClick: () => void;
	children: React.ReactNode;
	isActive?: boolean;
	disabled?: boolean;
	/** A number in a corner (the unread messages). */
	insignia?: number;
	className?: string;
}) {
	return (
		<WithTooltip content={help}>
			<Button
				size="icon-sm"
				variant={active ? "secondary" : "ghost"}
				onClick={onClick}
				aria-label={help}
				disabled={isDisabled}
				// `relative`: the unread badge goes in its corner, not in the bar's.
				className={cn("relative text-white hover:bg-white/10 hover:text-white", className)}
			>
				{children}
				{badge ? (
					<span className="pointer-events-none absolute -top-1 -right-1 min-w-4 rounded-full bg-primary px-1 text-[10px] leading-4 text-primary-foreground tabular-nums">
						{badge}
					</span>
				) : null}
			</Button>
		</WithTooltip>
	);
}

/**
 * **The table bar** (`capturas/pablo/00.jpg`): turn and round with their clock,
 * pause, undo and redo, random, tokens, log and chat in view, and in the "⋯" the
 * rest (graveyards, notes, playmat, settings, shortcuts, full screen, edit the deck)
 * with restart, end and leave apart at the end (all three ask first).
 */
export function TableBar(props: BarProps) {
	const mobile = useMobileTable();
	return mobile ? <MobileBar {...props} /> : <DesktopBar {...props} />;
}

type BarProps = {
	/** To animate its entrance and exit when hiding it (`table-screen.tsx`). */
	className?: string;
	onExit: () => void;
	onEditDeck: () => void;
	onRestart: () => void;
};

function DesktopBar({ className, onExit: onLeave, onEditDeck, onRestart }: BarProps) {
	const { t } = useLang();
	const turn = useTable((s) => s.general?.turn ?? null);
	const paused = useTable((s) => s.general?.paused ?? false);
	const mulligan = useTable((s) => s.general?.mulligan != null);
	const commander = useTable((s) => s.format === "commander");
	// The turn counts from the host's time: here it is corrected with the offset
	// Rust measures (0 in solitaire and on the host itself).
	const offset = useNet((s) => s.offsetMs);
	const [now, setNow] = useState(Date.now() + offset);
	useEffect(() => {
		setNow(Date.now() + offset);
		if (paused) return;
		const i = window.setInterval(() => setNow(Date.now() + offset), 1000);
		return () => window.clearInterval(i);
	}, [paused, offset]);
	const open = useScreen((s) => s.open);
	const viewing = useTable(boardOf);
	const panel = useScreen((s) => s.panel);
	const setPanel = useScreen((s) => s.setPanel);
	const unread = useChat((s) => s.unreadCount);
	const noteCount = useTable((s) => s.general?.notes.length ?? 0);
	const dayNight = useTable((s) => s.general?.designations.dayNight ?? null);
	const several = useTable((s) => s.seats.length > 1);
	// Over the network: no sparring, restart and end belong to the host, and
	// whoever is watching touches nothing of the game.
	const netRole = useNet((s) => s.role);
	const online = netRole !== null;
	const canManage = netRole === null || netRole === "host";
	const plays = netRole !== "spectator";
	const spectators = useNet(
		useShallow((s) => s.room.filter((x) => x.role === "spectator").map((x) => x.nickname)),
	);
	// On Android (also on a tablet) the app is already always full screen.
	const onAndroid = useIsMobile();
	const [follow, setFollow] = useFollowSetting();

	return (
		<div
			className={cn(
				"absolute top-2 left-1/2 z-[7000] flex w-max max-w-[calc(100%-1rem)] -translate-x-1/2 flex-wrap items-center justify-center gap-1 rounded-xl border border-white/10 bg-black/60 px-2 py-1 text-white shadow-lg backdrop-blur-md",
				className,
			)}
			data-tutorial="table-bar"
		>
			{!plays && (
				<span className="flex items-center gap-1 rounded-md bg-primary/20 px-1.5 py-0.5 text-[11px] font-medium text-primary">
					<Icon icon="lucide:eye" className="size-3.5" />
					{t("Watching")}
				</span>
			)}
			<TurnChip />
			<TurnControlChip />
			<StepStrip />
			<AttackChip />
			<WaitingChip />
			<span className="px-1.5 text-xs font-medium whitespace-nowrap tabular-nums">
				{mulligan || !turn || turn.number === 0
					? t("Mulligan")
					: t("Turn {n} · round {r}", { n: turn.number, r: turn.round })}
			</span>
			{turn && turn.number > 0 && (
				<span className="text-[11px] text-white/60 tabular-nums">{turnClock(turn, now)}</span>
			)}
			{dayNight && (
				<WithTooltip content={dayNight === "day" ? t("It's day") : t("It's night")}>
					<span
						className={cn(
							"flex items-center rounded-md px-1 py-0.5",
							dayNight === "day" ? "text-amber-300" : "text-indigo-300",
						)}
					>
						<Icon
							icon={dayNight === "day" ? "game-icons:sun" : "game-icons:moon"}
							className="size-4"
						/>
					</span>
				</WithTooltip>
			)}
			{plays && (
				<>
					<ControlButton
						help={paused ? t("Resume") : t("Pause")}
						onClick={() => void perform({ type: "pause", value: !paused })}
						isActive={paused}
					>
						{paused ? (
							<Icon icon="lucide:play" className="size-4" />
						) : (
							<Icon icon="lucide:pause" className="size-4" />
						)}
					</ControlButton>
					<RespondButton />
					<span className="mx-0.5 h-5 w-px bg-white/15" />
					<ControlButton help={t("Undo (Ctrl+Z)")} onClick={() => void op.undo()}>
						<Icon icon="lucide:undo-2" className="size-4" />
					</ControlButton>
					<ControlButton help={t("Redo (Ctrl+Y)")} onClick={() => void op.redo()}>
						<Icon icon="lucide:redo-2" className="size-4" />
					</ControlButton>
					<span className="mx-0.5 h-5 w-px bg-white/15" />
					<ControlButton help={t("Dice and coins")} onClick={() => open({ kind: "random" })}>
						<Icon icon="game-icons:rolling-dices" className="size-4" />
					</ControlButton>
					{commander && (
						<ControlButton
							help={t("Commander damage")}
							onClick={() => open({ kind: "commanderDamage" })}
						>
							<Icon icon="game-icons:crown" className="size-4" />
						</ControlButton>
					)}
					<ControlButton help={t("Create token")} onClick={() => open({ kind: "tokens" })}>
						<Icon icon="lucide:square-stack" className="size-4" />
					</ControlButton>
				</>
			)}
			{spectators.length > 0 && (
				<TapHelp help={t("Watching: {names}", { names: spectators.join(", ") })}>
					<span
						className="flex items-center gap-1 px-1 text-[11px] text-white/70 tabular-nums"
						role="img"
						aria-label={t("Watching: {names}", { names: spectators.join(", ") })}
					>
						<Icon icon="lucide:eye" className="size-3.5" />
						{spectators.length}
					</span>
				</TapHelp>
			)}
			<ControlButton
				help={t("Game log")}
				isActive={panel === "log"}
				onClick={() => setPanel(panel === "log" ? null : "log")}
			>
				<Icon icon="lucide:history" className="size-4" />
			</ControlButton>
			{(online || several) && (
				<ControlButton
					help={t("Chat")}
					isActive={panel === "chat"}
					insignia={panel === "chat" ? 0 : unread}
					onClick={() => setPanel(panel === "chat" ? null : "chat")}
				>
					<Icon icon="lucide:message-square" className="size-4" />
				</ControlButton>
			)}
			<BoardLayoutSelector className="text-white hover:bg-white/10 hover:text-white" />
			{!online && <SparringButton />}
			{/* What is used less goes here; leaving, ending and restarting at the end, apart. */}
			<DropdownMenu>
				<WithTooltip content={t("More")}>
					<DropdownMenuTrigger asChild>
						<Button
							size="icon-sm"
							variant="ghost"
							aria-label={t("More")}
							className="relative text-white hover:bg-white/10 hover:text-white"
							data-tutorial="table-more"
						>
							<Icon icon="lucide:ellipsis" className="size-4" />
							{noteCount > 0 && panel !== "notes" ? (
								<span className="pointer-events-none absolute top-0.5 right-0.5 size-1.5 rounded-full bg-primary" />
							) : null}
						</Button>
					</DropdownMenuTrigger>
				</WithTooltip>
				<DropdownMenuContent align="end" className="z-[9000] w-64 text-xs">
					<OverviewMenuItem />
					{plays && commander && (
						<DropdownMenuItem onSelect={() => open({ kind: "commanderDamage" })}>
							<Icon icon="game-icons:crown" />
							{t("Commander damage")}
						</DropdownMenuItem>
					)}
					<DropdownMenuItem
						onSelect={() => open({ kind: "zone", player: viewing, zone: "graveyard" })}
					>
						<Icon icon="game-icons:tombstone" />
						{t("Graveyards and exile")}
					</DropdownMenuItem>
					<EffectsMenuItem />
					<DropdownMenuItem onSelect={() => setPanel(panel === "notes" ? null : "notes")}>
						<Icon icon="lucide:sticky-note" />
						{t("Notes")}
						{noteCount > 0 && <span className="ml-auto tabular-nums">{noteCount}</span>}
					</DropdownMenuItem>
					{plays && (
						<DropdownMenuItem onSelect={() => open({ kind: "playmat" })}>
							<Icon icon="lucide:image" />
							{t("Playmat")}
						</DropdownMenuItem>
					)}
					{several && (
						<DropdownMenuToggleItem checked={follow} onCheckedChange={(on) => setFollow(on)}>
							<Icon icon="lucide:eye" />
							{t("Follow the player whose turn it is")}
						</DropdownMenuToggleItem>
					)}
					<DropdownMenuSeparator />
					<DropdownMenuItem onSelect={() => open({ kind: "settings" })}>
						<Icon icon="lucide:settings-2" />
						{t("Table settings")}
					</DropdownMenuItem>
					{/* With a finger there is no keyboard: the shortcuts entry is not shown. */}
					<DropdownMenuItem
						onSelect={() => open({ kind: "shortcuts" })}
						className="[[data-touch]_&]:hidden"
					>
						<Icon icon="lucide:keyboard" />
						{t("Keyboard shortcuts (?)")}
					</DropdownMenuItem>
					{!onAndroid && (
						<DropdownMenuItem onSelect={() => void toggleFullscreen()}>
							<Icon icon="lucide:expand" />
							{t("Full screen")}
							<DropdownMenuShortcut>F11</DropdownMenuShortcut>
						</DropdownMenuItem>
					)}
					{!online && (
						<DropdownMenuItem onSelect={onEditDeck}>
							<Icon icon="lucide:pencil" />
							{t("Edit this deck")}
						</DropdownMenuItem>
					)}
					<DropdownMenuItem onSelect={() => hideBar(true)}>
						<Icon icon="lucide:chevron-up" />
						{t("Hide the bar")}
					</DropdownMenuItem>
					<DropdownMenuSeparator />
					{/* Each of these three asks first (`table-screen.tsx`, the end dialog). */}
					{canManage && (
						<>
							<DropdownMenuItem onSelect={onRestart}>
								<Icon icon="lucide:rotate-ccw" />
								{t("Restart (same list, new game)")}
							</DropdownMenuItem>
							<DropdownMenuItem onSelect={() => open({ kind: "finish" })}>
								<Icon icon="game-icons:checkered-flag" />
								{t("End the game")}
							</DropdownMenuItem>
						</>
					)}
					<DropdownMenuItem variant="destructive" onSelect={onLeave}>
						<Icon icon="lucide:log-out" />
						{t("Leave the table")}
					</DropdownMenuItem>
				</DropdownMenuContent>
			</DropdownMenu>
		</div>
	);
}

/** «Effects on the table», with how many there are. */
function EffectsMenuItem() {
	const { t } = useLang();
	const n = useTable((s) => (s.general?.linked?.length ?? 0) + (s.general?.holds?.length ?? 0));
	return (
		<DropdownMenuItem onSelect={() => useScreen.getState().open({ kind: "tableEffects" })}>
			<Icon icon="lucide:link-2" />
			{t("Effects on the table")}
			{n > 0 && <span className="ml-auto tabular-nums">{n}</span>}
		</DropdownMenuItem>
	);
}

function hideBar(on: boolean) {
	useUi.getState().setTableSettings({ barHidden: on });
}

/**
 * With the bar hidden, a small tab at the top center brings it back (on mobile,
 * stuck to the left like the upright bar).
 */
export function BarTab({ className }: { className?: string }) {
	const { t } = useLang();
	const mobile = useMobileTable();
	const { horizontal } = useFormFactor();
	return (
		<WithTooltip content={t("Show the bar")}>
			<button
				type="button"
				aria-label={t("Show the bar")}
				onClick={() => hideBar(false)}
				data-tutorial="table-bar"
				className={cn(
					"absolute top-0 z-[7000] flex items-center justify-center rounded-b-lg border border-t-0 border-white/10 bg-black/60 text-white shadow-lg backdrop-blur-md hover:bg-black/80",
					mobile && !horizontal ? "left-1" : "left-1/2 -translate-x-1/2",
					mobile ? "h-6 w-11 !min-h-6 !min-w-11" : "h-4 w-10",
					className,
				)}
			>
				<Icon icon="lucide:chevron-down" className={mobile ? "size-4" : "size-3.5"} />
			</button>
		</WithTooltip>
	);
}

/**
 * The mobile bar buttons: somewhat smaller than the general touch minimum
 * (2.5 rem, `index.css`), which with the bar of a phone held sideways ate into the board.
 * With `!` because the `index.css` rule weighs more than a class.
 */
const MOBILE_BUTTON = "size-9 !min-h-9 !min-w-9";

/** What the mobile bar shows: the turn and the most used buttons; the rest, in "⋯". */
function MobileBar({ className, onExit: onLeave, onEditDeck, onRestart }: BarProps) {
	const { t } = useLang();
	const turn = useTable((s) => s.general?.turn ?? null);
	const paused = useTable((s) => s.general?.paused ?? false);
	const mulligan = useTable((s) => s.general?.mulligan != null);
	const commander = useTable((s) => s.format === "commander");
	const offset = useNet((s) => s.offsetMs);
	const [now, setNow] = useState(Date.now() + offset);
	useEffect(() => {
		setNow(Date.now() + offset);
		if (paused) return;
		const i = window.setInterval(() => setNow(Date.now() + offset), 1000);
		return () => window.clearInterval(i);
	}, [paused, offset]);
	const open = useScreen((s) => s.open);
	const viewing = useTable(boardOf);
	const panel = useScreen((s) => s.panel);
	const setPanel = useScreen((s) => s.setPanel);
	const unread = useChat((s) => s.unreadCount);
	const noteCount = useTable((s) => s.general?.notes.length ?? 0);
	const several = useTable((s) => s.seats.length > 1);
	const dayNight = useTable((s) => s.general?.designations.dayNight ?? null);
	const netRole = useNet((s) => s.role);
	const online = netRole !== null;
	const canManage = netRole === null || netRole === "host";
	const plays = netRole !== "spectator";
	const spectators = useNet(
		useShallow((s) => s.room.filter((x) => x.role === "spectator").map((x) => x.nickname)),
	);
	const onAndroid = useIsMobile();
	// Upright (~390 dp wide) the bar goes in a single row stuck to the left, up to
	// "Pass turn": the hand, life, log and chat move to the "⋯" menu.
	const { horizontal } = useFormFactor();
	return (
		<div
			// Compact: on a phone sideways (~390 dp high) what matters is the board. The
			// buttons come down to ~37 px (`MOBILE_BUTTON`) and it leaves room on the sides for the
			// player bar and "Pass turn".
			className={cn(
				"absolute top-1 z-[7000] flex items-center gap-0 rounded-xl border border-white/10 bg-black/60 px-0.5 text-white shadow-lg backdrop-blur-md",
				horizontal
					? "left-1/2 w-max max-w-[calc(100%-7rem)] -translate-x-1/2 flex-wrap justify-center"
					: "left-1 max-w-[calc(100%-3.5rem)] flex-nowrap",
				className,
			)}
			data-tutorial="table-bar"
		>
			<ControlButton className={MOBILE_BUTTON} help={t("Leave the table")} onClick={onLeave}>
				<Icon icon="lucide:log-out" className="size-[1.125rem]" />
			</ControlButton>
			{/* In two lines: whose turn it is does not fit beside the number without taking room from the buttons. */}
			<span className="flex min-w-16 flex-col justify-center gap-px px-1.5 leading-tight">
				<span className="flex min-w-0 items-center gap-1">
					<TurnChip compact />
					<TurnControlChip compact />
					<StepStrip compact />
					<AttackChip compact />
				</span>
				{/* The clock is never cut: if something does not fit, it is the text. Alone, upright, the
				    round is always the turn and is left out. */}
				<span
					className={cn(
						"flex min-w-0 items-baseline whitespace-nowrap tabular-nums",
						several ? "text-[10px] text-white/70" : "text-xs font-medium",
					)}
				>
					<span className="min-w-0 truncate">
						{mulligan || !turn || turn.number === 0
							? t("Mulligan")
							: !several && !horizontal && turn.round === turn.number
								? t("Turn {n}", { n: turn.number })
								: t("Turn {n} · round {r}", { n: turn.number, r: turn.round })}
					</span>
					{turn && turn.number > 0 && (
						<span
							className={cn(
								"ml-1.5 shrink-0",
								several ? "text-[10px]" : "text-[11px] text-white/60",
							)}
						>
							{turnClock(turn, now)}
						</span>
					)}
				</span>
			</span>
			{dayNight && (
				<span
					className={cn("px-1", dayNight === "day" ? "text-amber-300" : "text-indigo-300")}
					role="img"
					aria-label={dayNight === "day" ? t("It's day") : t("It's night")}
				>
					<Icon
						icon={dayNight === "day" ? "game-icons:sun" : "game-icons:moon"}
						className="size-4"
					/>
				</span>
			)}
			{spectators.length > 0 && (
				<TapHelp help={t("Watching: {names}", { names: spectators.join(", ") })}>
					<span
						className="flex items-center gap-1 px-1 text-[11px] text-white/70 tabular-nums"
						role="img"
						aria-label={t("Watching: {names}", { names: spectators.join(", ") })}
					>
						<Icon icon="lucide:eye" className="size-3.5" />
						{spectators.length}
					</span>
				</TapHelp>
			)}
			{plays && (
				<>
					<ControlButton className={MOBILE_BUTTON} help={t("Undo")} onClick={() => void op.undo()}>
						<Icon icon="lucide:undo-2" className="size-[1.125rem]" />
					</ControlButton>
					<ControlButton className={MOBILE_BUTTON} help={t("Redo")} onClick={() => void op.redo()}>
						<Icon icon="lucide:redo-2" className="size-[1.125rem]" />
					</ControlButton>
					<RespondButton compact={!horizontal} className="!min-h-9 !min-w-9" />
					{horizontal && (
						<ControlButton
							className={MOBILE_BUTTON}
							help={t("Hand")}
							onClick={() => useScreen.getState().setLayer("hand")}
						>
							<Icon icon="lucide:hand" className="size-[1.125rem]" />
						</ControlButton>
					)}
				</>
			)}
			{horizontal && (
				<>
					<ControlButton
						className={MOBILE_BUTTON}
						help={t("Life")}
						onClick={() => useScreen.getState().setLayer("life")}
					>
						<Icon icon="game-icons:hearts" className="size-[1.125rem]" />
					</ControlButton>
					<ControlButton
						className={MOBILE_BUTTON}
						help={t("Game log")}
						onClick={() => setPanel(panel === "log" ? null : "log")}
					>
						<Icon icon="lucide:history" className="size-[1.125rem]" />
					</ControlButton>
				</>
			)}
			{horizontal && (online || several) && (
				<ControlButton
					className={MOBILE_BUTTON}
					help={t("Chat")}
					insignia={panel === "chat" ? 0 : unread}
					onClick={() => setPanel(panel === "chat" ? null : "chat")}
				>
					<Icon icon="lucide:message-square" className="size-[1.125rem]" />
				</ControlButton>
			)}
			{!online && <SparringButton compact />}
			<DropdownMenu>
				<DropdownMenuTrigger asChild>
					<Button
						size="icon-sm"
						variant="ghost"
						aria-label={t("More")}
						className={cn("text-white hover:bg-white/10 hover:text-white", MOBILE_BUTTON)}
					>
						<Icon icon="lucide:ellipsis" className="size-[1.125rem]" />
					</Button>
				</DropdownMenuTrigger>
				<DropdownMenuContent align="end" className="z-[9000] w-64 text-xs">
					{/* Upright they do not fit in the bar: they go here. */}
					{!horizontal && (
						<>
							{plays && (
								<DropdownMenuItem onSelect={() => useScreen.getState().setLayer("hand")}>
									<Icon icon="lucide:hand" />
									{t("Hand")}
								</DropdownMenuItem>
							)}
							<DropdownMenuItem onSelect={() => useScreen.getState().setLayer("life")}>
								<Icon icon="game-icons:hearts" />
								{t("Life")}
							</DropdownMenuItem>
							<DropdownMenuItem onSelect={() => setPanel("log")}>
								<Icon icon="lucide:history" />
								{t("Game log")}
							</DropdownMenuItem>
							{(online || several) && (
								<DropdownMenuItem onSelect={() => setPanel("chat")}>
									<Icon icon="lucide:message-square" />
									{t("Chat")}
									{unread > 0 && <span className="ml-auto tabular-nums">{unread}</span>}
								</DropdownMenuItem>
							)}
							<DropdownMenuSeparator />
						</>
					)}
					{plays && (
						<>
							<DropdownMenuItem onSelect={() => void perform({ type: "pause", value: !paused })}>
								<Icon icon={paused ? "lucide:play" : "lucide:pause"} />
								{paused ? t("Resume") : t("Pause")}
							</DropdownMenuItem>
							<DropdownMenuItem onSelect={() => open({ kind: "random" })}>
								<Icon icon="game-icons:rolling-dices" />
								{t("Dice and coins")}
							</DropdownMenuItem>
							<OverviewMenuItem />
							{commander && (
								<DropdownMenuItem onSelect={() => open({ kind: "commanderDamage" })}>
									<Icon icon="game-icons:crown" />
									{t("Commander damage")}
								</DropdownMenuItem>
							)}
							<DropdownMenuItem onSelect={() => open({ kind: "tokens" })}>
								<Icon icon="lucide:square-stack" />
								{t("Create token")}
							</DropdownMenuItem>
						</>
					)}
					<DropdownMenuItem
						onSelect={() => open({ kind: "zone", player: viewing, zone: "graveyard" })}
					>
						<Icon icon="game-icons:tombstone" />
						{t("Graveyards and exile")}
					</DropdownMenuItem>
					<EffectsMenuItem />
					<DropdownMenuItem onSelect={() => setPanel("notes")}>
						<Icon icon="lucide:sticky-note" />
						{t("Notes")}
						{noteCount > 0 && <span className="ml-auto tabular-nums">{noteCount}</span>}
					</DropdownMenuItem>
					{plays && (
						<DropdownMenuItem onSelect={() => open({ kind: "playmat" })}>
							<Icon icon="lucide:image" />
							{t("Playmat")}
						</DropdownMenuItem>
					)}
					<DropdownMenuItem onSelect={() => open({ kind: "settings" })}>
						<Icon icon="lucide:settings-2" />
						{t("Table settings")}
					</DropdownMenuItem>
					{!onAndroid && (
						<DropdownMenuItem onSelect={() => void toggleFullscreen()}>
							<Icon icon="lucide:expand" />
							{t("Full screen")}
							<DropdownMenuShortcut>F11</DropdownMenuShortcut>
						</DropdownMenuItem>
					)}
					<DropdownMenuItem onSelect={() => hideBar(true)}>
						<Icon icon="lucide:chevron-up" />
						{t("Hide the bar")}
					</DropdownMenuItem>
					<DropdownMenuSeparator />
					{canManage && (
						<>
							<DropdownMenuItem onSelect={onRestart}>
								<Icon icon="lucide:rotate-ccw" />
								{t("Restart (same list, new game)")}
							</DropdownMenuItem>
							<DropdownMenuItem onSelect={() => open({ kind: "finish" })}>
								<Icon icon="game-icons:checkered-flag" />
								{t("End the game")}
							</DropdownMenuItem>
						</>
					)}
					{!online && (
						<DropdownMenuItem onSelect={onEditDeck}>
							<Icon icon="lucide:pencil" />
							{t("Edit this deck")}
						</DropdownMenuItem>
					)}
				</DropdownMenuContent>
			</DropdownMenu>
		</div>
	);
}

/** «Table overview» in the «⋯» menu: only with more than one player. */
function OverviewMenuItem() {
	const { t } = useLang();
	const several = useTable((s) => s.seats.length > 1);
	if (!several) return null;
	return (
		<DropdownMenuItem onSelect={() => useScreen.getState().open({ kind: "overview" })}>
			<Icon icon="lucide:layout-dashboard" />
			{t("Table overview")}
		</DropdownMenuItem>
	);
}
