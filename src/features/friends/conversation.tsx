import { useCallback, useEffect, useRef, useState } from "react";
import type { FriendMessage } from "@/bindings/FriendMessage";
import type { FriendView } from "@/bindings/FriendView";
import { EmojiButton } from "@/components/emoji/emoji-button";
import { insertAtCursor } from "@/components/emoji/insert";
import { Icon } from "@/components/icon";
import { useLang } from "@/components/language-provider";
import { MenuButton, MenuRow } from "@/components/menu-sheet";
import { Button } from "@/components/ui/button";
import {
	DropdownMenu,
	DropdownMenuContent,
	DropdownMenuItem,
	DropdownMenuTrigger,
} from "@/components/ui/dropdown-menu";
import { Input } from "@/components/ui/input";
import { ScrollArea } from "@/components/ui/scroll-area";
import { WithTooltip } from "@/components/ui/with-tooltip";
import { currentFormFactor, useFormFactor } from "@/lib/form-factor";
import { call, on } from "@/lib/ipc";
import { localeOf } from "@/lib/languages";
import { cn } from "@/lib/utils";
import { friendName, useFriends, useTyping } from "@/stores/friends-store";
import { useNet } from "@/stores/net-store";
import { useUi } from "@/stores/ui-store";
import { NameAndNote } from "./names";
import { ReportDialog, Security } from "./security";

/** How often, at most, “typing” is notified (the other side shows it for 6 s). */
const TYPING_NOTICE_MS = 3000;

/** The longest a message can be (Rust checks it too). */
export const MAX_MESSAGE = 2000;

/**
 * **The conversation with a friend** (plan D4 and D5): the messages, the field with the emoji
 * button and, if this app has a network game open as host, “Invite to a game”.
 */
export function Conversation({
	friend,
	onError,
}: {
	friend: FriendView;
	onError: (e: unknown) => void;
}) {
	const { t, lang } = useLang();
	const [messages, setMessages] = useState<FriendMessage[]>([]);
	const [text, setText] = useState("");
	const [security, setSecurity] = useState(false);
	const [report, setReport] = useState(false);
	const [rename, setRename] = useState(false);
	const isTyping = useTyping(friend.key);
	const name = friendName(friend);
	const lastNotice = useRef(0);
	// “I am typing”, at most every 3 s and only with something written.
	const notifyTyping = (next: string) => {
		const now = Date.now();
		if (!next.trim() || now - lastNotice.current < TYPING_NOTICE_MS) return;
		lastNotice.current = now;
		void call("friends_typing", { key: friend.key }).catch(() => {});
	};
	const field = useRef<HTMLInputElement>(null);
	const cursor = useRef<{ start: number | null; end: number | null } | null>(null);
	const final = useRef<HTMLDivElement>(null);
	const gameCode = useNet((s) => (s.role === "host" && !s.started ? s.code : null));
	// Without a game of your own waiting you can still invite (it is created on arriving at “Play”);
	// not if you are already playing or are a guest in someone else's.
	const canInvite = useNet((s) => s.role === null || (s.role === "host" && !s.started));
	const timeFormat = new Intl.DateTimeFormat(localeOf(lang), {
		hour: "2-digit",
		minute: "2-digit",
	});

	const load = useCallback(async () => {
		const v = await call("friends_conversation", { key: friend.key, before: null });
		setMessages(v);
		await call("friends_mark_read", { key: friend.key });
	}, [friend.key]);

	// On open: the conversation, “read”, and the `sync` every 10 s while it is visible.
	useEffect(() => {
		void load().catch(onError);
		void call("friends_pace", { chatOpen: true });
		const unlisten = on("friends://messages", (keys) => {
			if (keys.includes(friend.key)) void load().catch(() => {});
		});
		return () => {
			void call("friends_pace", { chatOpen: false });
			void unlisten.then((f) => f());
		};
	}, [friend.key, load, onError]);

	useEffect(() => {
		const f = requestAnimationFrame(() => final.current?.scrollIntoView({ block: "end" }));
		return () => cancelAnimationFrame(f);
	}, [messages]);

	const update = (m: FriendMessage) =>
		setMessages((v) => [...v.filter((x) => x.id !== m.id), m].sort((a, b) => a.order - b.order));

	const send = async () => {
		const clean = text.trim();
		if (!clean) return;
		try {
			const r = await call("friends_send", { key: friend.key, text: clean });
			setText("");
			cursor.current = null;
			// The next thing typed notifies again straight away.
			lastNotice.current = 0;
			update(r.message);
			if (r.error) onError(r.error);
		} catch (e) {
			onError(e);
		}
	};
	const retry = async (id: number) => {
		try {
			const r = await call("friends_retry", { id });
			update(r.message);
			if (r.error) onError(r.error);
		} catch (e) {
			onError(e);
		}
	};
	const invite = async () => {
		if (!gameCode) {
			// Like in Steam: “Play” creates the game with the chosen deck and sends them the invitation.
			useFriends.getState().requestInvite(friend.key);
			useFriends.getState().close();
			useUi.getState().setView("table");
			return;
		}
		try {
			const r = await call("friends_invite", { key: friend.key, code: gameCode });
			update(r.message);
			if (r.error) onError(r.error);
		} catch (e) {
			onError(e);
		}
	};
	const join = (code: string) => {
		useFriends.getState().requestJoin(code);
		useFriends.getState().close();
		useUi.getState().setView("table");
	};
	const insertEmoji = (emoji: string) => {
		const el = field.current;
		const hadFocus = el !== null && document.activeElement === el;
		const sel = hadFocus
			? { start: el.selectionStart, end: el.selectionEnd }
			: (cursor.current ?? { start: null, end: null });
		const r = insertAtCursor(text, sel.start, sel.end, emoji, MAX_MESSAGE);
		if (!r) return;
		setText(r.text);
		cursor.current = { start: r.cursor, end: r.cursor };
		requestAnimationFrame(() => {
			const c = field.current;
			if (!c) return;
			if (!currentFormFactor().touch) c.focus();
			c.setSelectionRange(r.cursor, r.cursor);
		});
	};

	const remove = () =>
		void call("friends_remove", { key: friend.key })
			.then(() => useFriends.getState().showChat(null))
			.catch(onError);
	const block = () =>
		void call("friends_block", { key: friend.key, block: true })
			.then(() => useFriends.getState().showChat(null))
			.catch(onError);

	return (
		<div className="flex min-h-0 flex-1 flex-col gap-2">
			{/* Without the dialog header (in landscape with the keyboard), the X is at this height. */}
			<div className="flex items-center gap-1.5 landscape:[[data-form-factor=phone][data-keyboard]_&]:pr-8">
				<WithTooltip content={t("Back to the list")}>
					<Button
						size="icon-sm"
						variant="ghost"
						aria-label={t("Back to the list")}
						onClick={() => useFriends.getState().showChat(null)}
					>
						<Icon icon="lucide:arrow-left" className="size-4" />
					</Button>
				</WithTooltip>
				<span
					className={cn(
						"size-2.5 shrink-0 rounded-full",
						friend.online ? "bg-emerald-500" : "bg-muted-foreground/40",
					)}
					role="img"
					aria-label={friend.online ? t("Online") : t("Offline")}
				/>
				<span className="flex min-w-0 flex-1 flex-col">
					<span className="truncate text-sm font-semibold">{name}</span>
					{isTyping ? (
						<span className="truncate text-[11px] text-primary">{t("Typing…")}</span>
					) : (
						friend.alias && (
							<span className="truncate text-[11px] text-muted-foreground">{friend.nickname}</span>
						)
					)}
				</span>
				<FriendMenu
					title={name}
					actions={[
						{
							icon: "lucide:pencil",
							text: t("Name and note"),
							onClick: () => setRename(true),
						},
						{
							icon: friend.verified ? "lucide:shield-check" : "lucide:shield",
							text: t("Safety number"),
							onClick: () => setSecurity(true),
						},
						{ icon: "lucide:user-minus", text: t("Remove friend"), onClick: remove },
						{ icon: "lucide:ban", text: t("Block"), onClick: block, destructive: true },
						{
							icon: "lucide:flag",
							text: t("Report"),
							onClick: () => setReport(true),
							destructive: true,
						},
					]}
				/>
			</div>

			{friend.note && (
				<button
					type="button"
					onClick={() => setRename(true)}
					className="flex items-start gap-2 rounded-lg border border-dashed p-2 text-left text-xs text-muted-foreground hover:bg-accent"
				>
					<Icon icon="lucide:sticky-note" className="mt-px size-4 shrink-0" />
					<span className="line-clamp-3 break-words whitespace-pre-wrap">{friend.note}</span>
				</button>
			)}
			{friend.keyChanged && (
				<button
					type="button"
					onClick={() => setSecurity(true)}
					className="flex items-center gap-2 rounded-lg border border-amber-500/60 p-2 text-left text-xs"
				>
					<Icon icon="lucide:shield-alert" className="size-4 shrink-0 text-amber-500" />
					{t(
						"{nickname}'s key has changed (did they reinstall the app?). Check the safety number.",
						{
							nickname: name,
						},
					)}
				</button>
			)}
			{!friend.keyValid && (
				<p className="rounded-lg border border-destructive p-2 text-xs text-destructive">
					{t("You can't message this person: their key isn't properly signed.")}
				</p>
			)}

			<ScrollArea className="min-h-0 flex-1" viewportClassName="h-full">
				<div className="flex flex-col gap-1.5 p-1 text-xs">
					{messages.length === 0 && (
						<p className="p-4 text-center text-muted-foreground">{t("No messages yet.")}</p>
					)}
					{messages.map((m) => (
						<Bubble
							key={m.id}
							m={m}
							time={timeFormat.format(new Date(m.order))}
							onRetry={() => void retry(m.id)}
							onJoin={join}
						/>
					))}
					<div ref={final} />
				</div>
			</ScrollArea>

			<div className="flex flex-col gap-1.5">
				{canInvite && friend.keyValid && (
					<Button size="sm" variant="outline" onClick={() => void invite()}>
						<Icon icon="lucide:swords" className="size-4" />
						{gameCode ? t("Invite to your game") : t("Invite to a game")}
					</Button>
				)}
				<div className="flex gap-1.5">
					<Input
						ref={field}
						value={text}
						maxLength={MAX_MESSAGE}
						placeholder={t("Write a message…")}
						aria-label={t("Write a message…")}
						disabled={!friend.keyValid}
						onChange={(e) => {
							setText(e.target.value);
							notifyTyping(e.target.value);
						}}
						onBlur={(e) => {
							cursor.current = {
								start: e.currentTarget.selectionStart,
								end: e.currentTarget.selectionEnd,
							};
						}}
						onKeyDown={(e) => {
							if (e.key === "Enter") {
								e.preventDefault();
								void send();
							}
						}}
					/>
					<EmojiButton onPick={insertEmoji} disabled={!friend.keyValid} />
					<Button
						size="icon"
						onClick={() => void send()}
						disabled={!text.trim() || !friend.keyValid}
						aria-label={t("Send")}
					>
						<Icon icon="lucide:send" className="size-4" />
					</Button>
				</div>
			</div>
			<Security friend={friend} isOpen={security} onClose={() => setSecurity(false)} />
			<NameAndNote
				friend={friend}
				isOpen={rename}
				onClose={() => setRename(false)}
				onError={onError}
			/>
			<ReportDialog
				friend={friend}
				isOpen={report}
				onClose={() => setReport(false)}
				onError={onError}
			/>
		</div>
	);
}

function Bubble({
	m,
	time: timeFormat,
	onRetry,
	onJoin,
}: {
	m: FriendMessage;
	time: string;
	onRetry: () => void;
	onJoin: (code: string) => void;
}) {
	const { t } = useLang();
	const state: Record<string, string> = {
		pending: t("Sending…"),
		sent: t("Sent"),
		delivered: t("Delivered"),
		failed: t("Couldn't send"),
	};
	return (
		<div
			className={cn(
				"flex max-w-[85%] flex-col gap-0.5 rounded-xl px-2.5 py-1.5",
				m.mine ? "self-end bg-primary/15" : "self-start bg-muted/60",
			)}
		>
			{m.kind === "invitation" ? (
				<div className="flex flex-col gap-1.5">
					<span className="flex items-center gap-1.5 font-medium">
						<Icon icon="lucide:swords" className="size-4 text-primary" />
						{m.mine ? t("You sent a game invitation") : t("Invites you to a game")}
					</span>
					{!m.mine && (
						<Button size="sm" onClick={() => onJoin(m.text)}>
							{t("Join")}
						</Button>
					)}
				</div>
			) : (
				<span className="break-words whitespace-pre-wrap select-text">{m.text}</span>
			)}
			<span className="flex items-center gap-1 self-end text-[10px] text-muted-foreground">
				<span className="tabular-nums">{timeFormat}</span>
				{m.mine && <span>· {state[m.status] ?? m.status}</span>}
				{m.mine && m.status === "failed" && (
					<Button size="xs" variant="link" className="h-auto p-0" onClick={onRetry}>
						{t("Retry")}
					</Button>
				)}
			</span>
		</div>
	);
}

type FriendAction = {
	icon: string;
	text: string;
	onClick: () => void;
	destructive?: boolean;
};

/** A friend's secondary actions: a dropdown on desktop and a sheet that slides up on mobile. */
function FriendMenu({ title, actions }: { title: string; actions: FriendAction[] }) {
	const { t } = useLang();
	const mobile = useFormFactor().size === "phone";
	if (mobile) {
		return (
			<MenuButton label={t("More")} title={title}>
				{actions.map((a) => (
					<MenuRow
						key={a.icon}
						icon={a.icon}
						text={a.text}
						onClick={a.onClick}
						destructive={a.destructive}
					/>
				))}
			</MenuButton>
		);
	}
	return (
		<DropdownMenu>
			<WithTooltip content={t("More")}>
				<DropdownMenuTrigger asChild>
					<Button size="icon-sm" variant="ghost" aria-label={t("More")}>
						<Icon icon="lucide:more-horizontal" className="size-4" />
					</Button>
				</DropdownMenuTrigger>
			</WithTooltip>
			<DropdownMenuContent align="end" className="w-52">
				{actions.map((a) => (
					<DropdownMenuItem
						key={a.icon}
						variant={a.destructive ? "destructive" : "default"}
						onSelect={a.onClick}
					>
						<Icon icon={a.icon} className="size-4" />
						{a.text}
					</DropdownMenuItem>
				))}
			</DropdownMenuContent>
		</DropdownMenu>
	);
}
