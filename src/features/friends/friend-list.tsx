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

/** La lista: mi código, añadir, solicitudes, amigos y salir. */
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
	// Con un enlace de amigo, su código ya puesto (pedir lo pulsa la persona).
	const [code, setCode] = useState("");
	const addCards = useFriends((s) => s.anadir);
	// También si el enlace llega con la lista ya abierta.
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
	// El QR se pide al enseñarlo, y otra vez si el código cambia.
	const showingQr = qr !== null;
	useEffect(() => {
		if (showingQr && state.codigo)
			void call("friends_qr")
				.then((svg) => setQr(svg ?? ""))
				.catch(onError);
	}, [showingQr, state.codigo, onError]);
	const [busy, wrap] = useBusy();
	const [exit, setExit] = useState(false);

	// Un doble clic no lo manda dos veces.
	const run = (f: () => Promise<unknown>) => wrap(f).catch(onError);
	const fetchNow = (text = code) =>
		run(async () => {
			const r = await call("friends_request", { code: text.trim() });
			setCode("");
			onNotice(
				r === "accepted"
					? t("Ya sois amigos: esa persona también te lo había pedido.")
					: t("Solicitud enviada. Cuando la acepte, saldrá en tu lista."),
			);
		});
	const copyCode = async () => {
		if (state.codigo && (await copyText(state.codigo))) onNotice(t("Código copiado"));
	};
	// El enlace de la web: abre la app con el código puesto o lleva a descargarla.
	const link = async () =>
		state.codigo ? await call("deep_link_friend", { code: state.codigo }).catch(() => null) : null;
	const shareLink = async () => {
		const e = await link();
		if (!e) return;
		if (canShare) await shareText(e);
		else if (await copyText(e)) onNotice(t("Enlace copiado"));
	};

	// El QR de otro: su enlace de amigo (o el código suelto); Rust saca el código.
	const scan = async () => {
		const r = await scanQr();
		if (r.tipo === "leido") {
			setCode(r.texto);
			await fetchNow(r.texto);
		} else if (r.tipo === "sin-permiso") {
			toast.error(t("Sin permiso para usar la cámara."), {
				action: { label: t("Ajustes"), onClick: () => void openCameraSettings() },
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
					<span className="font-medium">{t("Tu código de amigo")}</span>
					{/* El código entero en una línea; los botones bajan si no caben (móvil). */}
					<div className="flex flex-wrap items-center gap-1.5">
						<span className="flex-1 font-mono text-base tracking-wider whitespace-nowrap select-text">
							{state.codigo ?? "…"}
						</span>
						<div className="ml-auto flex gap-1.5">
							<WithTooltip content={t("Copiar")}>
								<Button
									size="icon-sm"
									variant="outline"
									aria-label={t("Copiar")}
									disabled={!state.codigo}
									onClick={() => void copyCode()}
								>
									<Icon icon="lucide:copy" className="size-4" />
								</Button>
							</WithTooltip>
							<WithTooltip content={canShare ? t("Compartir") : t("Copiar enlace")}>
								<Button
									size="icon-sm"
									variant="outline"
									aria-label={canShare ? t("Compartir") : t("Copiar enlace")}
									disabled={!state.codigo}
									onClick={() => void shareLink()}
								>
									<Icon icon={canShare ? "lucide:share-2" : "lucide:link"} className="size-4" />
								</Button>
							</WithTooltip>
							<WithTooltip content={showingQr ? t("Ocultar el QR") : t("Enseñar el QR")}>
								<Button
									size="icon-sm"
									variant={showingQr ? "secondary" : "outline"}
									aria-label={showingQr ? t("Ocultar el QR") : t("Enseñar el QR")}
									aria-pressed={showingQr}
									disabled={!state.codigo}
									onClick={() => setQr(showingQr ? null : "")}
								>
									<Icon icon="lucide:qr-code" className="size-4" />
								</Button>
							</WithTooltip>
							<WithTooltip content={t("Cambiar el código (el viejo deja de valer)")}>
								<Button
									size="icon-sm"
									variant="outline"
									aria-label={t("Cambiar el código (el viejo deja de valer)")}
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
							alt={t("Código QR de tu código de amigo")}
							className="mx-auto size-48 max-w-full rounded-xl bg-white p-1"
						/>
					)}
					<span className="text-muted-foreground">
						{t("Pásaselo a quien quieras añadir; con él te pide amistad.")}
					</span>
				</section>

				<section className="flex flex-col gap-1.5 rounded-lg border p-2.5">
					<label htmlFor="codigo-amigo" className="font-medium">
						{t("Añadir con un código")}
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
							{t("Pedir")}
						</Button>
						{hasScanner && (
							<WithTooltip content={t("Escanear un QR")}>
								<Button
									size="icon-sm"
									variant="outline"
									aria-label={t("Escanear un QR")}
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
						<h3 className="px-1 font-medium">{t("Te piden amistad")}</h3>
						{state.recibidas.map((s) => (
							<RequestRow key={s.id} s={s}>
								<Button
									size="sm"
									disabled={busy}
									onClick={() =>
										void run(() => call("friends_respond", { id: s.id, accept: true }))
									}
								>
									{t("Aceptar solicitud")}
								</Button>
								<Button
									size="sm"
									variant="outline"
									disabled={busy}
									onClick={() =>
										void run(() => call("friends_respond", { id: s.id, accept: false }))
									}
								>
									{t("Rechazar")}
								</Button>
							</RequestRow>
						))}
					</section>
				)}

				<section className="flex flex-col gap-1.5">
					<h3 className="px-1 font-medium">{t("Amigos")}</h3>
					{state.amigos.length === 0 && (
						<p className="px-1 text-muted-foreground">
							{t("Aún no tienes amigos aquí. Pasa tu código o pide el de alguien.")}
						</p>
					)}
					{state.amigos.map((a) => (
						<FriendRow key={a.clave} a={a} />
					))}
				</section>

				{state.enviadas.length > 0 && (
					<section className="flex flex-col gap-1.5">
						<h3 className="px-1 font-medium">{t("Esperando respuesta")}</h3>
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
									{t("Retirar")}
								</Button>
							</RequestRow>
						))}
					</section>
				)}

				<div className="flex justify-end pt-1">
					<Button size="sm" variant="ghost" onClick={() => setExit(true)}>
						<Icon icon="lucide:log-out" className="size-4" />
						{t("Dejar de usar amigos")}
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
	// Debajo del nombre: «escribiendo…»; si no, su nombre (si le puse otro) y cuándo se le vio.
	const below = [a.alias ? a.apodo : null, seen ? t("Visto {cuando}", { cuando: seen }) : null]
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
				aria-label={a.enLinea ? t("Conectado") : t("Desconectado")}
			/>
			<span className="flex min-w-0 flex-1 flex-col">
				<span className="truncate font-medium">{friendName(a)}</span>
				{isTyping ? (
					<span className="truncate text-[11px] text-primary">{t("Escribiendo…")}</span>
				) : (
					below && <span className="truncate text-[11px] text-muted-foreground">{below}</span>
				)}
			</span>
			{a.nota && (
				<Icon
					icon="lucide:sticky-note"
					className="size-4 shrink-0 text-muted-foreground"
					aria-label={t("Tiene una nota")}
				/>
			)}
			{a.claveCambio && (
				<Icon
					icon="lucide:shield-alert"
					className="size-4 shrink-0 text-amber-500"
					aria-label={t("Su clave ha cambiado")}
				/>
			)}
			{a.verificado && !a.claveCambio && (
				<Icon
					icon="lucide:shield-check"
					className="size-4 shrink-0 text-emerald-500"
					aria-label={t("Verificado")}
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

/** Dejar de usar el servidor; si se quiere, que borre esta clave y lo de aquí. */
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
			titulo={t("¿Dejar de usar amigos?")}
			descripcion={t(
				"La app deja de llamar al servidor de Tapete. El resto de la app sigue igual, y puedes volver cuando quieras.",
			)}
			accion={t("Dejar de usarlo")}
			destructiva
			onConfirmar={() =>
				void call("friends_disable", { deleteServer: deleteOnServer, deleteLocal: deleteLocal })
					.then((e) => useFriends.getState().poner(e))
					.catch(onError)
			}
		>
			<div className="flex flex-col gap-2 text-xs">
				<label className="flex items-center justify-between gap-2.5">
					<span>{t("Borrar del servidor mi clave, mis amistades y mis mensajes")}</span>
					<Switch checked={deleteOnServer} onCheckedChange={setDeleteOnServer} />
				</label>
				<label className="flex items-center justify-between gap-2.5">
					<span>{t("Borrar también las conversaciones de este equipo")}</span>
					<Switch checked={deleteLocal} onCheckedChange={setDeleteLocal} />
				</label>
			</div>
		</ConfirmDialog>
	);
}
