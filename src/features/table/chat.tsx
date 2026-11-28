import { useEffect, useMemo, useRef, useState } from "react";
import { useShallow } from "zustand/react/shallow";
import type { PlayerId } from "@/bindings/PlayerId";
import type { Signal } from "@/bindings/Signal";
import { EmojiButton } from "@/components/emoji/emoji-button";
import { insertAtCursor } from "@/components/emoji/insert";
import { Icon } from "@/components/icon";
import { useLang } from "@/components/language-provider";
import { TapHelp } from "@/components/tap-help";
import { Button } from "@/components/ui/button";
import { Input } from "@/components/ui/input";
import { Popover, PopoverContent, PopoverTrigger } from "@/components/ui/popover";
import { ScrollArea } from "@/components/ui/scroll-area";
import { WithTooltip } from "@/components/ui/with-tooltip";
import { currentFormFactor } from "@/lib/form-factor";
import { localeOf } from "@/lib/languages";
import { cn } from "@/lib/utils";
import { useChat } from "@/stores/chat-store";
import { useReplay } from "@/stores/replay-store";
import { boardOf, useTable } from "@/stores/table-store";
import { perform } from "./actions";
import { useBoardLayout } from "./board-layout-selector";
import {
	chatMessages,
	communicationKey,
	FRIENDLY_MESSAGES,
	MAX_CHAT,
	PINGS,
	QUICK_MESSAGES,
	quickMessageText,
} from "./chat-logic";
import { useScreen } from "./screen";
import { SHORTCUTS } from "./shortcuts";

/**
 * **The table chat** (H5): messages of up to 500 characters and one-click quick
 * messages (Wait, Responding, OK…). It is all the engine's `Action::Chat` /
 * `Action::QuickNotice`, so it appears in the log and in the replay; muting
 * someone hides them only for me (`chat-store`).
 */
export function ChatPanel() {
	const { t, lang } = useLang();
	const log = useTable((s) => s.registro);
	const players = useTable((s) => s.jugadores);
	const seats = useTable(useShallow((s) => s.asientos));
	const me = useTable((s) => s.yo);
	const muted = useChat(useShallow((s) => s.silenciados));
	const toggle = useChat((s) => s.alternarSilencio);
	const replaying = useReplay((s) => s.activa !== null);
	const [text, setText] = useState("");
	const final = useRef<HTMLDivElement>(null);
	const inputRef = useRef<HTMLInputElement>(null);
	/** Where the cursor was when leaving the field: without focus, Android's
	 *  WebView moves it to the end when the text changes. */
	const cursor = useRef<{ inicio: number | null; fin: number | null } | null>(null);
	const messages = useMemo(() => chatMessages(log, muted), [log, muted]);
	const timeLabel = useMemo(
		() => new Intl.DateTimeFormat(localeOf(lang), { hour: "2-digit", minute: "2-digit" }),
		[lang],
	);
	const canWrite = me !== null && !replaying;

	// When opening the panel (or with Enter) the cursor goes to the field; the newest, at the end.
	useEffect(() => {
		// After the click on the tab, which keeps the focus if we do not wait.
		const f = requestAnimationFrame(() => inputRef.current?.focus());
		useChat.getState().marcarLeido();
		return () => cancelAnimationFrame(f);
	}, []);
	useEffect(() => {
		final.current?.scrollIntoView({ block: "end" });
	}, [messages.length]);

	const send = () => {
		const clean = text.trim();
		if (!clean || !canWrite) return;
		void perform({ que: "chat", texto: clean }).then((ok) => ok && setText(""));
	};
	/** The emoji goes where the cursor was (or replaces the selection). */
	const insertEmoji = (emoji: string) => {
		const el = inputRef.current;
		const hadFocus = el !== null && document.activeElement === el;
		const sel = hadFocus
			? { inicio: el.selectionStart, fin: el.selectionEnd }
			: (cursor.current ?? { inicio: null, fin: null });
		const r = insertAtCursor(text, sel.inicio, sel.fin, emoji, MAX_CHAT);
		if (!r) return;
		setText(r.texto);
		cursor.current = { inicio: r.cursor, fin: r.cursor };
		requestAnimationFrame(() => {
			const c = inputRef.current;
			if (!c) return;
			// On mobile the focus is not returned: it would open the keyboard on top.
			if (!currentFormFactor().tactil) c.focus();
			c.setSelectionRange(r.cursor, r.cursor);
		});
	};

	return (
		<div className="flex min-h-0 flex-1 flex-col gap-2">
			{seats.length > 1 && (
				<div className="flex flex-wrap gap-1 px-1">
					{seats
						.filter((id) => id !== me)
						.map((id) => {
							const isMuted = muted.includes(id);
							return (
								<WithTooltip key={id} content={isMuted ? t("Unmute") : t("Mute (only for me)")}>
									<Button
										size="xs"
										variant={isMuted ? "secondary" : "ghost"}
										className="gap-1"
										onClick={() => toggle(id)}
										aria-pressed={isMuted}
									>
										<span
											className="size-2 rounded-full"
											style={{ background: players[id]?.color }}
										/>
										{players[id]?.nombre ?? "?"}
										{isMuted ? (
											<Icon icon="lucide:mic-off" className="size-3" />
										) : (
											<Icon icon="lucide:mic" className="size-3" />
										)}
									</Button>
								</WithTooltip>
							);
						})}
				</div>
			)}
			<ScrollArea className="min-h-0 flex-1" viewportClassName="h-full">
				<div className="flex flex-col gap-1.5 p-1 text-xs">
					{messages.map((m) => (
						<div key={m.seq} className="flex flex-col rounded-lg bg-muted/40 px-2 py-1">
							<span className="flex items-center gap-1.5 text-[10px] text-muted-foreground">
								<span
									className="size-2 rounded-full"
									style={{ background: players[m.jugador]?.color }}
								/>
								<b className="font-medium text-foreground">{players[m.jugador]?.nombre ?? "?"}</b>
								<span className="tabular-nums">{timeLabel.format(new Date(m.tMs))}</span>
							</span>
							{m.texto !== null ? (
								<span className="break-words whitespace-pre-wrap">{m.texto}</span>
							) : (
								<span className="text-primary italic">{t(quickMessageText(m.aviso ?? "ok"))}</span>
							)}
						</div>
					))}
					{messages.length === 0 && (
						<p className="p-4 text-center text-muted-foreground">{t("No messages yet.")}</p>
					)}
					<div ref={final} />
				</div>
			</ScrollArea>
			{canWrite ? (
				<div className="flex flex-col gap-1.5">
					<div className="flex flex-wrap gap-1">
						{QUICK_MESSAGES.map((a) => (
							<WithTooltip key={a.tipo} content={a.tecla}>
								<Button
									size="xs"
									variant="outline"
									onClick={() => void perform({ que: "aviso", tipo: a.tipo })}
								>
									{t(a.texto)}
								</Button>
							</WithTooltip>
						))}
						<Popover>
							<PopoverTrigger asChild>
								<Button size="xs" variant="outline" aria-label={t("Friendly phrases")}>
									<Icon icon="lucide:smile" />
									{t("Phrases")}
								</Button>
							</PopoverTrigger>
							<PopoverContent align="end" className="flex w-72 flex-col gap-2 p-2.5 text-xs">
								<h4 className="text-[11px] font-semibold text-muted-foreground uppercase">
									{t("Friendly phrases")}
								</h4>
								<div className="flex flex-wrap gap-1.5">
									{FRIENDLY_MESSAGES.map((a) => (
										<Button
											key={a.tipo}
											size="xs"
											variant="secondary"
											onClick={() => void perform({ que: "aviso", tipo: a.tipo })}
										>
											{t(a.texto)}
										</Button>
									))}
								</div>
							</PopoverContent>
						</Popover>
					</div>
					<div className="flex gap-1.5">
						<Input
							ref={inputRef}
							value={text}
							maxLength={MAX_CHAT}
							placeholder={t("Write a message…")}
							aria-label={t("Write a message…")}
							onChange={(e) => setText(e.target.value)}
							onBlur={(e) => {
								cursor.current = {
									inicio: e.currentTarget.selectionStart,
									fin: e.currentTarget.selectionEnd,
								};
							}}
							onKeyDown={(e) => {
								if (e.key === "Enter") {
									e.preventDefault();
									send();
								} else if (e.key === "Escape") {
									e.currentTarget.blur();
								}
							}}
						/>
						<EmojiButton alElegir={insertEmoji} />
						<Button size="icon" onClick={send} disabled={!text.trim()} aria-label={t("Send")}>
							<Icon icon="lucide:send" className="size-4" />
						</Button>
					</div>
				</div>
			) : (
				<p className="px-1 text-center text-[11px] text-muted-foreground">
					{replaying ? t("You can't write during a replay.") : t("Spectators can't write.")}
				</p>
			)}
		</div>
	);
}

/** The speech bubble with the last thing a player said (a few seconds). */
export function ChatBubble({
	jugador: player,
	className,
}: {
	jugador: PlayerId;
	className?: string;
}) {
	const { t } = useLang();
	const b = useChat((s) => s.bocadillos[player]);
	if (!b) return null;
	return (
		<div
			className={cn(
				"pointer-events-none z-[7600] max-w-56 rounded-xl rounded-bl-sm border border-white/15 bg-black/80 px-2.5 py-1.5 text-xs break-words text-white shadow-lg backdrop-blur",
				className,
			)}
		>
			{b.texto !== null ? b.texto : t(quickMessageText(b.aviso ?? "ok"))}
		</div>
	);
}

/**
 * The speech bubbles of those whose miniature is not visible (the big board's
 * one and all of them if "one board only" is shown): a stack at the top left.
 */
export function FloatingChatBubbles() {
	const { config } = useBoardLayout();
	const seats = useTable(useShallow((s) => s.asientos));
	const large = useTable(boardOf);
	const withoutMini = seats.filter((id) => config.modo === "unico" || id === large);
	return (
		<div className="pointer-events-none absolute top-14 left-3 z-[7600] flex flex-col gap-1.5">
			{withoutMini.map((id) => (
				<NamedChatBubble key={id} jugador={id} />
			))}
		</div>
	);
}

function NamedChatBubble({ jugador: player }: { jugador: PlayerId }) {
	const speaks = useChat((s) => s.bocadillos[player] !== undefined);
	const j = useTable((s) => s.jugadores[player]);
	if (!speaks) return null;
	return (
		<div className="flex items-end gap-1.5">
			<span
				className="mb-1 rounded px-1.5 py-0.5 text-[10px] font-medium text-white"
				style={{ background: j?.color }}
			>
				{j?.nombre}
			</span>
			<ChatBubble jugador={player} />
		</div>
	);
}

const PING_ICONS: Record<Signal, string> = {
	sinRespuesta: "lucide:circle-check",
	espera: "lucide:hand",
	pensando: "lucide:brain",
	ausente: "lucide:user-x",
};

/** A player's priority signal, next to their name or life. */
export function PingBadge({
	jugador: player,
	className,
}: {
	jugador: PlayerId;
	className?: string;
}) {
	const { t } = useLang();
	const ping = useTable((s) => s.jugadores[player]?.senal ?? null);
	if (!ping) return null;
	const icon = PING_ICONS[ping];
	const text = PINGS.find((s) => s.senal === ping)?.texto ?? "";
	return (
		<TapHelp ayuda={t(text)}>
			<span
				className={cn(
					"inline-flex size-4 items-center justify-center rounded-full bg-primary text-primary-foreground",
					className,
				)}
				role="img"
				aria-label={t(text)}
			>
				<Icon icon={icon} className="size-2.5" />
			</span>
		</TapHelp>
	);
}

/**
 * The shortcuts for quick messages (Alt+1…6) and signals (Ctrl+Shift+1…4; Enter
 * to type is handled by the board). They go by the key's physical code: with
 * Shift or Alt a digit key changes symbol.
 */
export function useCommunicationShortcuts() {
	useEffect(() => {
		const handleKey = (e: KeyboardEvent) => {
			const el = e.target as HTMLElement | null;
			if (el && (el.tagName === "INPUT" || el.tagName === "TEXTAREA" || el.isContentEditable)) {
				return;
			}
			if (useReplay.getState().activa) return;
			if (useScreen.getState().dialogo || document.querySelector('[role="dialog"]')) return;
			const keyName = communicationKey(e);
			if (!keyName) return;
			const shortcut = SHORTCUTS.find((a) => a.contexto === "mesa" && a.tecla === keyName);
			if (!shortcut) return;
			e.preventDefault();
			shortcut.hacer(null);
		};
		window.addEventListener("keydown", handleKey);
		return () => window.removeEventListener("keydown", handleKey);
	}, []);
}
