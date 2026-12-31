import { Fragment, useEffect, useMemo } from "react";
import { useShallow } from "zustand/react/shallow";
import { AdaptiveDialog } from "@/components/adaptive-dialog";
import { Icon } from "@/components/icon";
import { useLang } from "@/components/language-provider";
import { Button } from "@/components/ui/button";
import { Dialog, DialogDescription, DialogTitle } from "@/components/ui/dialog";
import { ScrollArea } from "@/components/ui/scroll-area";
import { Tabs, TabsContent, TabsList, TabsTrigger } from "@/components/ui/tabs";
import { WithTooltip } from "@/components/ui/with-tooltip";
import { localeOf } from "@/lib/languages";
import { cn } from "@/lib/utils";
import { useChat } from "@/stores/chat-store";
import { useNet } from "@/stores/net-store";
import { useReplay } from "@/stores/replay-store";
import { useTable } from "@/stores/table-store";
import { perform } from "./actions";
import { ChatPanel } from "./chat";
import { enlargeHandlers } from "./enlarge";
import { type EventCategory, eventCategory } from "./event-categories";
import { eventText, textParts } from "./event-texts";
import { formatDuration } from "./game-end-logic";
import { cardToStack, turnDuration, visibleInLog } from "./log-logic";
import { NotesPanel } from "./notes";
import { PANEL_WIDTH, type TablePanel, useScreen } from "./screen";
import { useGhostCardHover } from "./sparring/ghost-preview";
import { useMobileTable } from "./table-format";
import { undoableLines } from "./undo-logic";

const ICONS: Record<EventCategory, string> = {
	move: "lucide:move",
	tap: "game-icons:clockwise-rotation",
	counters: "game-icons:abacus",
	life: "game-icons:hearts",
	command: "game-icons:crown",
	library: "game-icons:card-draw",
	turn: "game-icons:hourglass",
	random: "game-icons:rolling-dices",
	chat: "lucide:message-square",
	end: "game-icons:checkered-flag",
	sparring: "game-icons:ghost",
	undo: "lucide:undo-2",
	other: "lucide:dot",
};

const COLORS: Record<EventCategory, string> = {
	move: "text-sky-400",
	tap: "text-violet-400",
	counters: "text-amber-400",
	life: "text-rose-400",
	command: "text-orange-400",
	library: "text-emerald-400",
	turn: "text-primary",
	random: "text-fuchsia-400",
	chat: "text-muted-foreground",
	end: "text-primary",
	sparring: "text-purple-300",
	undo: "text-muted-foreground",
	other: "text-muted-foreground",
};

/**
 * **The panel beside the table** (H4): the game log and the chat in tabs. It
 * opens and closes with the bar button; it does not cover dialogs and the large
 * card view moves out of its way.
 */
export function SidePanel() {
	const mobile = useMobileTable();
	const panel = useScreen((s) => s.panel);
	if (!panel) return null;
	// On mobile it does not fit beside the table: it goes full screen, like a dialog.
	if (mobile) return <FullPanel panel={panel} />;
	return (
		<aside
			className="absolute top-14 right-2 bottom-2 z-[7500] flex flex-col gap-2 rounded-xl border border-white/10 bg-card p-2 shadow-2xl"
			style={{ width: PANEL_WIDTH }}
			data-tutorial="table-panel"
		>
			<PanelTabs panel={panel} withClose />
		</aside>
	);
}

/** The log, notes and chat full screen (mobile). "Back" closes it like any dialog. */
function FullPanel({ panel }: { panel: TablePanel }) {
	const { t } = useLang();
	return (
		<Dialog open onOpenChange={(o) => !o && useScreen.getState().setPanel(null)}>
			<AdaptiveDialog
				className="flex flex-col gap-2 sm:max-w-3xl"
				unsavedChanges={false}
				data-tutorial="table-panel"
			>
				<DialogTitle className="sr-only">{t("Game log")}</DialogTitle>
				<DialogDescription className="sr-only">
					{t("The game log, notes and chat.")}
				</DialogDescription>
				<PanelTabs panel={panel} withClose={false} />
			</AdaptiveDialog>
		</Dialog>
	);
}

function PanelTabs({ panel, withClose }: { panel: TablePanel; withClose: boolean }) {
	const { t } = useLang();
	const setPanel = useScreen((s) => s.setPanel);
	const unread = useChat((s) => s.unreadCount);
	const change = (p: string) => {
		setPanel(p as TablePanel);
		if (p === "chat") useChat.getState().markRead();
	};
	return (
		<Tabs value={panel} onValueChange={change} className="flex min-h-0 flex-1 flex-col gap-2">
			<div className={cn("flex items-center gap-1.5", !withClose && "pr-10")}>
				<TabsList className="flex-1">
					<TabsTrigger value="log">{t("Log")}</TabsTrigger>
					<TabsTrigger value="notes">{t("Notes")}</TabsTrigger>
					<TabsTrigger value="chat">
						{t("Chat")}
						{unread > 0 && panel !== "chat" && (
							<span className="rounded-full bg-primary px-1.5 text-[10px] text-primary-foreground tabular-nums">
								{unread}
							</span>
						)}
					</TabsTrigger>
				</TabsList>
				{withClose && (
					<WithTooltip content={t("Close")}>
						<Button
							size="icon-sm"
							variant="ghost"
							onClick={() => setPanel(null)}
							aria-label={t("Close")}
						>
							<Icon icon="lucide:x" className="size-4" />
						</Button>
					</WithTooltip>
				)}
			</div>
			<TabsContent value="log" className="flex min-h-0 flex-1 flex-col">
				<LogList />
			</TabsContent>
			<TabsContent value="notes" className="flex min-h-0 flex-1 flex-col">
				<NotesPanel />
			</TabsContent>
			<TabsContent value="chat" className="flex min-h-0 flex-1 flex-col">
				<ChatPanel />
			</TabsContent>
		</Tabs>
	);
}

/**
 * **The game log**: each event in one phrase with its icon and time, the latest
 * on top. Hovering over a card's name shows it large; "To the stack" (the last
 * plays to the battlefield) and "Undo up to here" (online, on what is
 * mine since the last play of somebody else) appear when hovering over the line.
 */
function LogList() {
	const { t, lang } = useLang();
	const log = useTable((s) => s.log);
	const cards = useTable((s) => s.cards);
	const players = useTable((s) => s.players);
	const me = useTable((s) => s.me);
	const online = useNet((s) => s.role !== null);
	const canUndo = useMemo(() => undoableLines(log, me, online), [log, me, online]);
	const replaying = useReplay((s) => s.isActive !== null);
	const seats = useTable(useShallow((s) => s.seats));
	const filter = useScreen((s) => s.logFilter);
	const focus = useScreen((s) => s.logFocus);
	const timeLabel = useMemo(
		() =>
			new Intl.DateTimeFormat(localeOf(lang), {
				hour: "2-digit",
				minute: "2-digit",
				second: "2-digit",
			}),
		[lang],
	);
	const lines = useMemo(
		() =>
			log.flatMap((ev, i) => {
				if (!visibleInLog(ev)) return [];
				// Filtered to a player: only what they did.
				if (filter !== null && (ev.actor.type !== "player" || ev.actor.id !== filter)) return [];
				const ms = turnDuration(log, i);
				return [
					{
						ev,
						i,
						text: eventText(
							ev,
							{ cards: cards, players: players, general: useTable.getState().general },
							t,
							true,
							ms === null ? undefined : formatDuration(ms),
						),
					},
				];
			}),
		[log, cards, players, t, filter],
	);
	// Opening it from the "N things happened" pill: it goes to that event.
	useEffect(() => {
		if (focus === null) return;
		document.querySelector(`[data-seq="${focus}"]`)?.scrollIntoView({ block: "center" });
	}, [focus]);
	return (
		<>
			{seats.length > 1 && (
				<div className="flex flex-wrap gap-1 p-1">
					{[null, ...seats].map((id) => (
						<button
							key={id ?? "all"}
							type="button"
							aria-pressed={filter === id}
							onClick={() => useScreen.getState().setLogFilter(id)}
							className={cn(
								"rounded-full border px-2 py-0.5 text-[11px]",
								filter === id ? "border-primary bg-primary/15" : "bg-muted/40",
							)}
						>
							{id === null ? t("Everyone") : (players[id]?.name ?? "?")}
						</button>
					))}
				</div>
			)}
			<ScrollArea className="min-h-0 flex-1" viewportClassName="h-full">
				<div className="flex flex-col gap-0.5 p-1 text-xs">
					{[...lines].reverse().map(({ ev, i, text }) => {
						const category = eventCategory(ev);
						const icon = ICONS[category];
						const stackedCard = replaying ? null : cardToStack(log, i, cards);
						return (
							<div
								key={ev.seq}
								data-seq={Number(ev.seq)}
								className={cn(
									"group flex items-start gap-1.5 rounded px-1.5 py-1 hover:bg-muted/60",
									focus === Number(ev.seq) && "bg-primary/15",
								)}
							>
								<Icon icon={icon} className={cn("mt-0.5 size-3.5 shrink-0", COLORS[category])} />
								<span className="min-w-0 flex-1">
									<span className="break-words">
										{textParts(text).map((p, k) =>
											typeof p === "string" ? (
												<Fragment key={k}>{p}</Fragment>
											) : "ghost" in p ? (
												<GhostNameLink key={k} name={p.ghost} />
											) : (
												<CardNameLink key={k} card={p.card} name={p.name} />
											),
										)}
									</span>
									<span className="block text-[10px] text-muted-foreground tabular-nums">
										{timeLabel.format(new Date(Number(ev.tMs)))}
									</span>
								</span>
								<span className="flex shrink-0 items-center gap-0.5">
									{stackedCard !== null && (
										<Button
											size="xs"
											variant="outline"
											className="opacity-0 group-hover:opacity-100 [[data-touch]_&]:opacity-100"
											onClick={() => void perform({ type: "stackAfter", card: stackedCard })}
										>
											<Icon icon="lucide:layers" className="size-3" />
											{t("To stack")}
										</Button>
									)}
									{!replaying && canUndo.has(Number(ev.seq)) && (
										<WithTooltip content={t("Undo to here")}>
											<Button
												size="icon-sm"
												variant="ghost"
												className="opacity-0 group-hover:opacity-100 [[data-touch]_&]:opacity-100"
												onClick={() => void perform({ type: "undo", until: Number(ev.seq) })}
												aria-label={t("Undo to here")}
											>
												<Icon icon="lucide:undo-2" className="size-3.5" />
											</Button>
										</WithTooltip>
									)}
								</span>
							</div>
						);
					})}
					{log.length === 0 && (
						<p className="p-4 text-center text-muted-foreground">
							{t("Nothing has happened yet.")}
						</p>
					)}
				</div>
			</ScrollArea>
		</>
	);
}

/** The ghost card's name in the log: on hover it appears large. */
function GhostNameLink({ name }: { name: string }) {
	const hover = useGhostCardHover(name);
	return (
		<span
			className="cursor-help font-medium underline decoration-dotted underline-offset-2"
			{...hover}
		>
			{name}
		</span>
	);
}

/** A card's name in the log: on hover it appears large. */
function CardNameLink({ card, name }: { card: number; name: string }) {
	const exists = useTable((s) => s.cards[card] !== undefined);
	if (!exists) return <>{name}</>;
	return (
		<span
			className="cursor-help font-medium underline decoration-dotted underline-offset-2"
			{...enlargeHandlers(card)}
		>
			{name}
		</span>
	);
}
