import { useCallback, useEffect, useRef, useState } from "react";
import type { FriendView } from "@/bindings/FriendView";
import type { MensajeAmigo } from "@/bindings/MensajeAmigo";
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
	amigo: friend,
	onError,
}: {
	amigo: FriendView;
	onError: (e: unknown) => void;
}) {
	const { t, lang } = useLang();
	const [messages, setMessages] = useState<MensajeAmigo[]>([]);
	const [text, setText] = useState("");
	const [security, setSecurity] = useState(false);
	const [report, setReport] = useState(false);
	const [rename, setRename] = useState(false);
	const isTyping = useTyping(friend.clave);
	const name = friendName(friend);
	const lastNotice = useRef(0);
	// “I am typing”, at most every 3 s and only with something written.
	const notifyTyping = (next: string) => {
		const now = Date.now();
		if (!next.trim() || now - lastNotice.current < TYPING_NOTICE_MS) return;
		lastNotice.current = now;
		void call("friends_typing", { key: friend.clave }).catch(() => {});
	};
	const field = useRef<HTMLInputElement>(null);
	const cursor = useRef<{ inicio: number | null; fin: number | null } | null>(null);
	const final = useRef<HTMLDivElement>(null);
	const gameCode = useNet((s) => (s.papel === "anfitrion" && !s.empezada ? s.codigo : null));
	// Without a game of your own waiting you can still invite (it is created on arriving at “Play”);
	// not if you are already playing or are a guest in someone else's.
	const canInvite = useNet((s) => s.papel === null || (s.papel === "anfitrion" && !s.empezada));
	const timeFormat = new Intl.DateTimeFormat(localeOf(lang), {
		hour: "2-digit",
		minute: "2-digit",
	});

	const load = useCallback(async () => {
		const v = await call("friends_conversation", { key: friend.clave, before: null });
		setMessages(v);
		await call("friends_mark_read", { key: friend.clave });
	}, [friend.clave]);

	// On open: the conversation, “read”, and the `sync` every 10 s while it is visible.
	useEffect(() => {
		void load().catch(onError);
		void call("friends_pace", { chatOpen: true });
		const unlisten = on("amigos://mensajes", (keys) => {
			if (keys.includes(friend.clave)) void load().catch(() => {});
		});
		return () => {
			void call("friends_pace", { chatOpen: false });
			void unlisten.then((f) => f());
		};
	}, [friend.clave, load, onError]);

	useEffect(() => {
		const f = requestAnimationFrame(() => final.current?.scrollIntoView({ block: "end" }));
		return () => cancelAnimationFrame(f);
	}, [messages]);

	const update = (m: MensajeAmigo) =>
		setMessages((v) => [...v.filter((x) => x.id !== m.id), m].sort((a, b) => a.orden - b.orden));

	const send = async () => {
		const clean = text.trim();
		if (!clean) return;
		try {
			const r = await call("friends_send", { key: friend.clave, text: clean });
			setText("");
			cursor.current = null;
			// The next thing typed notifies again straight away.
			lastNotice.current = 0;
			update(r.mensaje);
			if (r.error) onError(r.error);
		} catch (e) {
			onError(e);
		}
	};
	const retry = async (id: number) => {
		try {
			const r = await call("friends_retry", { id });
			update(r.mensaje);
			if (r.error) onError(r.error);
		} catch (e) {
			onError(e);
		}
	};
	const invite = async () => {
		if (!gameCode) {
			// Like in Steam: “Play” creates the game with the chosen deck and sends them the invitation.
			useFriends.getState().pedirInvitar(friend.clave);
			useFriends.getState().cerrar();
			useUi.getState().setVista("mesa");
			return;
		}
		try {
			const r = await call("friends_invite", { key: friend.clave, code: gameCode });
			update(r.mensaje);
			if (r.error) onError(r.error);
		} catch (e) {
			onError(e);
		}
	};
	const join = (code: string) => {
		useFriends.getState().pedirUnirse(code);
		useFriends.getState().cerrar();
		useUi.getState().setVista("mesa");
	};
	const insertEmoji = (emoji: string) => {
		const el = field.current;
		const hadFocus = el !== null && document.activeElement === el;
		const sel = hadFocus
			? { inicio: el.selectionStart, fin: el.selectionEnd }
			: (cursor.current ?? { inicio: null, fin: null });
		const r = insertAtCursor(text, sel.inicio, sel.fin, emoji, MAX_MESSAGE);
		if (!r) return;
		setText(r.texto);
		cursor.current = { inicio: r.cursor, fin: r.cursor };
		requestAnimationFrame(() => {
			const c = field.current;
			if (!c) return;
			if (!currentFormFactor().tactil) c.focus();
			c.setSelectionRange(r.cursor, r.cursor);
		});
	};

	const remove = () =>
		void call("friends_remove", { key: friend.clave })
			.then(() => useFriends.getState().verChat(null))
			.catch(onError);
	const block = () =>
		void call("friends_block", { key: friend.clave, block: true })
			.then(() => useFriends.getState().verChat(null))
			.catch(onError);

	return (
		<div className="flex min-h-0 flex-1 flex-col gap-2">
			{/* Without the dialog header (in landscape with the keyboard), the X is at this height. */}
			<div className="flex items-center gap-1.5 landscape:[[data-formato=movil][data-teclado]_&]:pr-8">
				<WithTooltip content={t("Back to the list")}>
					<Button
						size="icon-sm"
						variant="ghost"
						aria-label={t("Back to the list")}
						onClick={() => useFriends.getState().verChat(null)}
					>
						<Icon icon="lucide:arrow-left" className="size-4" />
					</Button>
				</WithTooltip>
				<span
					className={cn(
						"size-2.5 shrink-0 rounded-full",
						friend.enLinea ? "bg-emerald-500" : "bg-muted-foreground/40",
					)}
					role="img"
					aria-label={friend.enLinea ? t("Online") : t("Offline")}
				/>
				<span className="flex min-w-0 flex-1 flex-col">
					<span className="truncate text-sm font-semibold">{name}</span>
					{isTyping ? (
						<span className="truncate text-[11px] text-primary">{t("Typing…")}</span>
					) : (
						friend.alias && (
							<span className="truncate text-[11px] text-muted-foreground">{friend.apodo}</span>
						)
					)}
				</span>
				<FriendMenu
					titulo={name}
					acciones={[
						{
							icono: "lucide:pencil",
							texto: t("Name and note"),
							onClick: () => setRename(true),
						},
						{
							icono: friend.verificado ? "lucide:shield-check" : "lucide:shield",
							texto: t("Safety number"),
							onClick: () => setSecurity(true),
						},
						{ icono: "lucide:user-minus", texto: t("Remove friend"), onClick: remove },
						{ icono: "lucide:ban", texto: t("Block"), onClick: block, destructiva: true },
						{
							icono: "lucide:flag",
							texto: t("Report"),
							onClick: () => setReport(true),
							destructiva: true,
						},
					]}
				/>
			</div>

			{friend.nota && (
				<button
					type="button"
					onClick={() => setRename(true)}
					className="flex items-start gap-2 rounded-lg border border-dashed p-2 text-left text-xs text-muted-foreground hover:bg-accent"
				>
					<Icon icon="lucide:sticky-note" className="mt-px size-4 shrink-0" />
					<span className="line-clamp-3 break-words whitespace-pre-wrap">{friend.nota}</span>
				</button>
			)}
			{friend.claveCambio && (
				<button
					type="button"
					onClick={() => setSecurity(true)}
					className="flex items-center gap-2 rounded-lg border border-amber-500/60 p-2 text-left text-xs"
				>
					<Icon icon="lucide:shield-alert" className="size-4 shrink-0 text-amber-500" />
					{t("{apodo}'s key has changed (did they reinstall the app?). Check the safety number.", {
						apodo: name,
					})}
				</button>
			)}
			{!friend.claveValida && (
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
							hora={timeFormat.format(new Date(m.orden))}
							onReintentar={() => void retry(m.id)}
							onUnirse={join}
						/>
					))}
					<div ref={final} />
				</div>
			</ScrollArea>

			<div className="flex flex-col gap-1.5">
				{canInvite && friend.claveValida && (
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
						disabled={!friend.claveValida}
						onChange={(e) => {
							setText(e.target.value);
							notifyTyping(e.target.value);
						}}
						onBlur={(e) => {
							cursor.current = {
								inicio: e.currentTarget.selectionStart,
								fin: e.currentTarget.selectionEnd,
							};
						}}
						onKeyDown={(e) => {
							if (e.key === "Enter") {
								e.preventDefault();
								void send();
							}
						}}
					/>
					<EmojiButton alElegir={insertEmoji} disabled={!friend.claveValida} />
					<Button
						size="icon"
						onClick={() => void send()}
						disabled={!text.trim() || !friend.claveValida}
						aria-label={t("Send")}
					>
						<Icon icon="lucide:send" className="size-4" />
					</Button>
				</div>
			</div>
			<Security amigo={friend} abierto={security} onCerrar={() => setSecurity(false)} />
			<NameAndNote
				amigo={friend}
				abierto={rename}
				onCerrar={() => setRename(false)}
				onError={onError}
			/>
			<ReportDialog
				amigo={friend}
				abierto={report}
				onCerrar={() => setReport(false)}
				onError={onError}
			/>
		</div>
	);
}

function Bubble({
	m,
	hora: timeFormat,
	onReintentar: onRetry,
	onUnirse: onJoin,
}: {
	m: MensajeAmigo;
	hora: string;
	onReintentar: () => void;
	onUnirse: (code: string) => void;
}) {
	const { t } = useLang();
	const state: Record<string, string> = {
		pendiente: t("Sending…"),
		enviado: t("Sent"),
		entregado: t("Delivered"),
		fallido: t("Couldn't send"),
	};
	return (
		<div
			className={cn(
				"flex max-w-[85%] flex-col gap-0.5 rounded-xl px-2.5 py-1.5",
				m.mio ? "self-end bg-primary/15" : "self-start bg-muted/60",
			)}
		>
			{m.tipo === "invitacion" ? (
				<div className="flex flex-col gap-1.5">
					<span className="flex items-center gap-1.5 font-medium">
						<Icon icon="lucide:swords" className="size-4 text-primary" />
						{m.mio ? t("You sent a game invitation") : t("Invites you to a game")}
					</span>
					{!m.mio && (
						<Button size="sm" onClick={() => onJoin(m.texto)}>
							{t("Join")}
						</Button>
					)}
				</div>
			) : (
				<span className="break-words whitespace-pre-wrap select-text">{m.texto}</span>
			)}
			<span className="flex items-center gap-1 self-end text-[10px] text-muted-foreground">
				<span className="tabular-nums">{timeFormat}</span>
				{m.mio && <span>· {state[m.estado] ?? m.estado}</span>}
				{m.mio && m.estado === "fallido" && (
					<Button size="xs" variant="link" className="h-auto p-0" onClick={onRetry}>
						{t("Retry")}
					</Button>
				)}
			</span>
		</div>
	);
}

type FriendAction = {
	icono: string;
	texto: string;
	onClick: () => void;
	destructiva?: boolean;
};

/** A friend's secondary actions: a dropdown on desktop and a sheet that slides up on mobile. */
function FriendMenu({
	titulo: title,
	acciones: actions,
}: {
	titulo: string;
	acciones: FriendAction[];
}) {
	const { t } = useLang();
	const mobile = useFormFactor().tamano === "movil";
	if (mobile) {
		return (
			<MenuButton etiqueta={t("More")} titulo={title}>
				{actions.map((a) => (
					<MenuRow
						key={a.icono}
						icono={a.icono}
						texto={a.texto}
						onClick={a.onClick}
						destructiva={a.destructiva}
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
						key={a.icono}
						variant={a.destructiva ? "destructive" : "default"}
						onSelect={a.onClick}
					>
						<Icon icon={a.icono} className="size-4" />
						{a.texto}
					</DropdownMenuItem>
				))}
			</DropdownMenuContent>
		</DropdownMenu>
	);
}
