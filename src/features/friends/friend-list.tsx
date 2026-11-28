import { useEffect, useState } from "react";
import { toast } from "sonner";
import type { FriendsState } from "@/bindings/FriendsState";
import type { FriendView } from "@/bindings/FriendView";
import type { RequestView } from "@/bindings/RequestView";
import { ConfirmDialog } from "@/components/confirm";
import { Icon } from "@/components/icon";
import { useLang } from "@/components/language-provider";
import { Button } from "@/components/ui/button";
import { Input } from "@/components/ui/input";
import { ScrollArea } from "@/components/ui/scroll-area";
import { Switch } from "@/components/ui/switch";
import { WithTooltip } from "@/components/ui/with-tooltip";
import { copyText, shareText, useCanShare } from "@/features/table/share";
import { svgUrl } from "@/features/transfer/receive";
import { call } from "@/lib/ipc";
import { localeOf } from "@/lib/languages";
import { isScannerAvailable, openCameraSettings, scanQr } from "@/lib/scanner";
import { useBusy } from "@/lib/use-busy";
import { cn } from "@/lib/utils";
import { friendName, useFriends, useTyping } from "@/stores/friends-store";
import { seenAgo } from "./last-seen";
import { YourName } from "./names";

/** The list: my code, add, requests, friends and leave. */
export function FriendList({
	estado: state,
	onError,
	onAviso: onNotice,
}: {
	estado: FriendsState;
	onError: (e: unknown) => void;
	onAviso: (text: string) => void;
}) {
	const { t, lang } = useLang();
	// With a friend link, its code is already filled in (the person presses to request).
	const [code, setCode] = useState("");
	const addCards = useFriends((s) => s.anadir);
	// Also if the link arrives with the list already open.
	useEffect(() => {
		if (!addCards) return;
		setCode(addCards);
		useFriends.getState().pedirAnadir(null);
	}, [addCards]);
	const canShare = useCanShare();
	const [qr, setQr] = useState<string | null>(null);
	const [hasScanner, setHasScanner] = useState(false);
	useEffect(() => {
		void isScannerAvailable().then(setHasScanner);
	}, []);
	// The QR is requested when it is shown, and again if the code changes.
	const showingQr = qr !== null;
	useEffect(() => {
		if (showingQr && state.codigo)
			void call("friends_qr")
				.then((svg) => setQr(svg ?? ""))
				.catch(onError);
	}, [showingQr, state.codigo, onError]);
	const [busy, wrap] = useBusy();
	const [exit, setExit] = useState(false);

	// A double click does not send it twice.
	const run = (f: () => Promise<unknown>) => wrap(f).catch(onError);
	const fetchNow = (text = code) =>
		run(async () => {
			const r = await call("friends_request", { code: text.trim() });
			setCode("");
			onNotice(
				r === "accepted"
					? t("You're now friends: that person had asked you too.")
					: t("Request sent. Once they accept it, they'll appear in your list."),
			);
		});
	const copyCode = async () => {
		if (state.codigo && (await copyText(state.codigo))) onNotice(t("Code copied"));
	};
	// The web link: it opens the app with the code filled in or leads to downloading it.
	const link = async () =>
		state.codigo ? await call("deep_link_friend", { code: state.codigo }).catch(() => null) : null;
	const shareLink = async () => {
		const e = await link();
		if (!e) return;
		if (canShare) await shareText(e);
		else if (await copyText(e)) onNotice(t("Link copied"));
	};

	// Someone else's QR: their friend link (or the bare code); Rust extracts the code.
	const scan = async () => {
		const r = await scanQr();
		if (r.tipo === "leido") {
			setCode(r.texto);
			await fetchNow(r.texto);
		} else if (r.tipo === "sin-permiso") {
			toast.error(t("No permission to use the camera."), {
				action: { label: t("Settings"), onClick: () => void openCameraSettings() },
			});
		}
	};

	return (
		<ScrollArea className="min-h-0 flex-1" viewportClassName="h-full">
			<div className="flex flex-col gap-2.5 p-1 text-xs">
				{state.avisos.map((a) => (
					<div
						key={a.id}
						className={cn(
							"rounded-lg border p-2.5",
							a.nivel === "critical" && "border-destructive text-destructive",
							a.nivel === "warning" && "border-amber-500/60",
						)}
					>
						{a.textos[lang] ?? a.textos.en ?? a.textos.es ?? ""}
					</div>
				))}

				<YourName onError={onError} />

				<section className="flex flex-col gap-1.5 rounded-lg border p-2.5">
					<span className="font-medium">{t("Your friend code")}</span>
					{/* The whole code on one line; the buttons drop down if they do not fit (mobile). */}
					<div className="flex flex-wrap items-center gap-1.5">
						<span className="flex-1 font-mono text-base tracking-wider whitespace-nowrap select-text">
							{state.codigo ?? "…"}
						</span>
						<div className="ml-auto flex gap-1.5">
							<WithTooltip content={t("Copy")}>
								<Button
									size="icon-sm"
									variant="outline"
									aria-label={t("Copy")}
									disabled={!state.codigo}
									onClick={() => void copyCode()}
								>
									<Icon icon="lucide:copy" className="size-4" />
								</Button>
							</WithTooltip>
							<WithTooltip content={canShare ? t("Share") : t("Copy link")}>
								<Button
									size="icon-sm"
									variant="outline"
									aria-label={canShare ? t("Share") : t("Copy link")}
									disabled={!state.codigo}
									onClick={() => void shareLink()}
								>
									<Icon icon={canShare ? "lucide:share-2" : "lucide:link"} className="size-4" />
								</Button>
							</WithTooltip>
							<WithTooltip content={showingQr ? t("Hide QR code") : t("Show QR code")}>
								<Button
									size="icon-sm"
									variant={showingQr ? "secondary" : "outline"}
									aria-label={showingQr ? t("Hide QR code") : t("Show QR code")}
									aria-pressed={showingQr}
									disabled={!state.codigo}
									onClick={() => setQr(showingQr ? null : "")}
								>
									<Icon icon="lucide:qr-code" className="size-4" />
								</Button>
							</WithTooltip>
							<WithTooltip content={t("Change the code (the old one stops working)")}>
								<Button
									size="icon-sm"
									variant="outline"
									aria-label={t("Change the code (the old one stops working)")}
									disabled={busy}
									onClick={() => void run(() => call("friends_new_code"))}
								>
									<Icon icon="lucide:refresh-cw" className="size-4" />
								</Button>
							</WithTooltip>
						</div>
					</div>
					{qr && (
						<img
							src={svgUrl(qr)}
							alt={t("QR code of your friend code")}
							className="mx-auto size-48 max-w-full rounded-xl bg-white p-1"
						/>
					)}
					<span className="text-muted-foreground">
						{t("Give it to whoever you want to add; they use it to send you a friend request.")}
					</span>
				</section>

				<section className="flex flex-col gap-1.5 rounded-lg border p-2.5">
					<label htmlFor="codigo-amigo" className="font-medium">
						{t("Add with a code")}
					</label>
					<div className="flex gap-1.5">
						<Input
							id="codigo-amigo"
							value={code}
							placeholder="TAP-XXXX-XXXX"
							autoComplete="off"
							spellCheck={false}
							onChange={(e) => setCode(e.target.value)}
							onKeyDown={(e) => {
								if (e.key === "Enter" && code.trim()) void fetchNow();
							}}
						/>
						<Button size="sm" disabled={!code.trim() || busy} onClick={() => void fetchNow()}>
							{t("Request")}
						</Button>
						{hasScanner && (
							<WithTooltip content={t("Scan a QR code")}>
								<Button
									size="icon-sm"
									variant="outline"
									aria-label={t("Scan a QR code")}
									disabled={busy}
									onClick={() => void scan()}
								>
									<Icon icon="lucide:scan-line" className="size-4" />
								</Button>
							</WithTooltip>
						)}
					</div>
				</section>

				{state.recibidas.length > 0 && (
					<section className="flex flex-col gap-1.5">
						<h3 className="px-1 font-medium">{t("Friend requests")}</h3>
						{state.recibidas.map((s) => (
							<RequestRow key={s.id} s={s}>
								<Button
									size="sm"
									disabled={busy}
									onClick={() =>
										void run(() => call("friends_respond", { id: s.id, accept: true }))
									}
								>
									{t("Accept")}
								</Button>
								<Button
									size="sm"
									variant="outline"
									disabled={busy}
									onClick={() =>
										void run(() => call("friends_respond", { id: s.id, accept: false }))
									}
								>
									{t("Decline")}
								</Button>
							</RequestRow>
						))}
					</section>
				)}

				<section className="flex flex-col gap-1.5">
					<h3 className="px-1 font-medium">{t("Friends")}</h3>
					{state.amigos.length === 0 && (
						<p className="px-1 text-muted-foreground">
							{t("You don't have any friends here yet. Share your code or ask someone for theirs.")}
						</p>
					)}
					{state.amigos.map((a) => (
						<FriendRow key={a.clave} a={a} />
					))}
				</section>

				{state.enviadas.length > 0 && (
					<section className="flex flex-col gap-1.5">
						<h3 className="px-1 font-medium">{t("Waiting for a reply")}</h3>
						{state.enviadas.map((s) => (
							<RequestRow key={s.id} s={s}>
								<Button
									size="sm"
									variant="outline"
									disabled={busy}
									onClick={() =>
										void run(() => call("friends_respond", { id: s.id, accept: false }))
									}
								>
									{t("Withdraw")}
								</Button>
							</RequestRow>
						))}
					</section>
				)}

				<div className="flex justify-end pt-1">
					<Button size="sm" variant="ghost" onClick={() => setExit(true)}>
						<Icon icon="lucide:log-out" className="size-4" />
						{t("Stop using friends")}
					</Button>
				</div>
			</div>
			<LeaveDialog abierto={exit} onCerrar={() => setExit(false)} onError={onError} />
		</ScrollArea>
	);
}

function RequestRow({ s, children }: { s: RequestView; children: React.ReactNode }) {
	return (
		<div className="flex items-center gap-2 rounded-lg border p-2">
			<Icon icon="lucide:user-round" className="size-4 shrink-0 text-muted-foreground" />
			<span className="min-w-0 flex-1 truncate font-medium">{s.apodo}</span>
			{children}
		</div>
	);
}

function FriendRow({ a }: { a: FriendView }) {
	const { t, lang } = useLang();
	const seen = a.enLinea ? null : seenAgo(a.visto, localeOf(lang));
	const isTyping = useTyping(a.clave);
	// Under the name: “typing…”; otherwise, their name (if I gave them another) and when they were
	// seen.
	const below = [a.alias ? a.apodo : null, seen ? t("Seen {cuando}", { cuando: seen }) : null]
		.filter(Boolean)
		.join(" · ");
	return (
		<button
			type="button"
			onClick={() => useFriends.getState().verChat(a.clave)}
			className="flex min-h-11 items-center gap-2 rounded-lg border p-2 text-left hover:bg-accent active:bg-accent"
		>
			<span
				className={cn(
					"size-2.5 shrink-0 rounded-full",
					a.enLinea ? "bg-emerald-500" : "bg-muted-foreground/40",
				)}
				role="img"
				aria-label={a.enLinea ? t("Online") : t("Offline")}
			/>
			<span className="flex min-w-0 flex-1 flex-col">
				<span className="truncate font-medium">{friendName(a)}</span>
				{isTyping ? (
					<span className="truncate text-[11px] text-primary">{t("Typing…")}</span>
				) : (
					below && <span className="truncate text-[11px] text-muted-foreground">{below}</span>
				)}
			</span>
			{a.nota && (
				<Icon
					icon="lucide:sticky-note"
					className="size-4 shrink-0 text-muted-foreground"
					aria-label={t("Has a note")}
				/>
			)}
			{a.claveCambio && (
				<Icon
					icon="lucide:shield-alert"
					className="size-4 shrink-0 text-amber-500"
					aria-label={t("Their key has changed")}
				/>
			)}
			{a.verificado && !a.claveCambio && (
				<Icon
					icon="lucide:shield-check"
					className="size-4 shrink-0 text-emerald-500"
					aria-label={t("Verified")}
				/>
			)}
			{a.sinLeer > 0 && (
				<span className="rounded-full bg-primary px-1.5 text-[10px] font-semibold text-primary-foreground tabular-nums">
					{a.sinLeer}
				</span>
			)}
			<Icon icon="lucide:chevron-right" className="size-4 shrink-0 text-muted-foreground" />
		</button>
	);
}

/** Stop using the server; optionally, have it delete this key and what is here. */
function LeaveDialog({
	abierto: isOpen,
	onCerrar: onClose,
	onError,
}: {
	abierto: boolean;
	onCerrar: () => void;
	onError: (e: unknown) => void;
}) {
	const { t } = useLang();
	const [deleteOnServer, setDeleteOnServer] = useState(true);
	const [deleteLocal, setDeleteLocal] = useState(false);
	return (
		<ConfirmDialog
			abierto={isOpen}
			onCerrar={onClose}
			titulo={t("Stop using friends?")}
			descripcion={t(
				"The app stops contacting the Tapete server. The rest of the app stays the same, and you can come back whenever you like.",
			)}
			accion={t("Stop using it")}
			destructiva
			onConfirmar={() =>
				void call("friends_disable", { deleteServer: deleteOnServer, deleteLocal: deleteLocal })
					.then((e) => useFriends.getState().poner(e))
					.catch(onError)
			}
		>
			<div className="flex flex-col gap-2 text-xs">
				<label className="flex items-center justify-between gap-2.5">
					<span>{t("Delete my key, my friendships and my messages from the server")}</span>
					<Switch checked={deleteOnServer} onCheckedChange={setDeleteOnServer} />
				</label>
				<label className="flex items-center justify-between gap-2.5">
					<span>{t("Also delete the conversations on this device")}</span>
					<Switch checked={deleteLocal} onCheckedChange={setDeleteLocal} />
				</label>
			</div>
		</ConfirmDialog>
	);
}
