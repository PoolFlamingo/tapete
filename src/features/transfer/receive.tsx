import { type RefObject, useCallback, useEffect, useRef, useState } from "react";
import { toast } from "sonner";
import type { AppError } from "@/bindings/AppError";
import type { ReceiverState } from "@/bindings/ReceiverState";
import type { ResultadoPasar } from "@/bindings/ResultadoPasar";
import { Icon } from "@/components/icon";
import { useLang } from "@/components/language-provider";
import { Button } from "@/components/ui/button";
import { DialogCuerpo, DialogFooter } from "@/components/ui/dialog";
import { Input } from "@/components/ui/input";
import { Progress } from "@/components/ui/progress";
import { useFormFactor } from "@/lib/form-factor";
import { call } from "@/lib/ipc";
import { useIsMobile } from "@/lib/platform";
import { cn } from "@/lib/utils";
import { lendDeck, openDeck, type ReturnDeck } from "@/stores/deck-store";
import { useUi } from "@/stores/ui-store";
import { useImageDownload } from "./images";
import {
	anythingLeft,
	type Choice,
	canRespond,
	countdown,
	errorText,
	formatBytes,
	formatDigits,
	initialChoices,
	percent,
	replacedDecks,
	toDecisions,
} from "./logic";
import { DeckOffer } from "./offer";
import { ImagesProgressBar, Results } from "./parts";
import { useReceiver } from "./state";

/** Un SVG de Rust, como imagen (nada de pintar HTML ajeno). */
export function svgUrl(svg: string): string {
	return `data:image/svg+xml;utf8,${encodeURIComponent(svg)}`;
}

/**
 * **«Recibir»**: abre el modo de espera (Rust: `transfer_receive_open`), enseña
 * el QR y el código, deja aceptar a quien llega por la red local, enseña la
 * oferta para elegir y sigue lo que se recibe. Al irse de aquí, el modo se
 * cierra (y corta lo que hubiera en curso).
 */
export function ReceivePanel({ onCerrar: onClose }: { onCerrar: () => void }) {
	const { t, mensaje: message } = useLang();
	const [failure, setFailure] = useState<string | null>(null);
	// Lo que contesta `transfer_receive_open` vale hasta que llega el primer
	// evento (que puede perderse si se emite antes de empezar a escuchar).
	const [first, setFirst] = useState<ReceiverState | null>(null);
	const eventName = useReceiver();
	// «Recibir otro» aparta el último evento (el de «terminado»): si no, seguiría
	// mandando sobre lo que contesta `transfer_receive_open`.
	const [dismissed, setDismissed] = useState<ReceiverState | null>(null);
	const state = (eventName !== dismissed ? eventName : null) ?? first;
	// El deck abierto que se va a reemplazar, prestado a Rust hasta que acabe.
	const loans = useRef<ReturnDeck[]>([]);
	const giveBack = useCallback(() => {
		for (const d of loans.current.splice(0)) void d();
	}, []);
	const phase = state?.fase;
	useEffect(() => {
		if (phase !== "oferta" && phase !== "recibiendo") giveBack();
	}, [phase, giveBack]);
	useEffect(() => giveBack, [giveBack]);

	const open = useCallback(() => {
		setFailure(null);
		setDismissed(eventName);
		setFirst(null);
		call("transfer_receive_open")
			.then(setFirst)
			.catch((e) => {
				// Se ha cerrado antes de que terminara de abrirse: no es un fallo.
				if ((e as AppError | undefined)?.code !== "Cancelled") setFailure(errorText(e, t, message));
			});
	}, [t, message, eventName]);

	// Al entrar, se abre; al salir, se cierra (y se corta lo que hubiera).
	useEffect(() => {
		open();
		return () => {
			void call("transfer_receive_close").catch(() => {});
		};
		// Solo al montar y desmontar.
	}, []);

	if (failure) {
		return (
			<>
				<DialogCuerpo>
					<p className="p-1 text-destructive">{failure}</p>
				</DialogCuerpo>
				<DialogFooter>
					<Button size="sm" variant="outline" onClick={onClose}>
						{t("Cerrar")}
					</Button>
					<Button size="sm" onClick={open}>
						{t("Volver a intentarlo")}
					</Button>
				</DialogFooter>
			</>
		);
	}
	if (!state) {
		return (
			<DialogCuerpo>
				<div className="flex items-center justify-center gap-2 p-6 text-muted-foreground">
					<Icon icon="lucide:loader-2" className="size-4 animate-spin" />
					{t("Preparando…")}
				</div>
			</DialogCuerpo>
		);
	}
	switch (state.fase) {
		case "esperando":
			return <WaitingForSender estado={state} onCerrar={onClose} />;
		case "caducado":
			return (
				<>
					<DialogCuerpo>
						<p className="p-1">{t("El código ha caducado.")}</p>
					</DialogCuerpo>
					<DialogFooter>
						<Button size="sm" variant="outline" onClick={onClose}>
							{t("Cerrar")}
						</Button>
						<Button size="sm" onClick={open}>
							{t("Código nuevo")}
						</Button>
					</DialogFooter>
				</>
			);
		case "peticion":
			return <IncomingRequest estado={state} />;
		case "conectado":
			return (
				<>
					<DialogCuerpo>
						<div className="flex flex-col items-center gap-2 p-6 text-center">
							<Icon icon="lucide:loader-2" className="size-5 animate-spin text-muted-foreground" />
							<p>
								{t("Conectado con «{nombre}». Esperando a que mande los decks…", {
									nombre: state.remoto?.apodo || state.remoto?.huella || "",
								})}
							</p>
						</div>
					</DialogCuerpo>
					<Footer onCancelar={() => void call("transfer_receive_cancel")} />
				</>
			);
		case "oferta":
			return <OfferStep estado={state} prestados={loans} />;
		case "recibiendo":
			return (
				<>
					<DialogCuerpo>
						<TransferProgress estado={state} />
						<Results resultados={state.resultados} />
					</DialogCuerpo>
					<Footer onCancelar={() => void call("transfer_receive_cancel")} />
				</>
			);
		default:
			return <ReceiveResult estado={state} onCerrar={onClose} onOtro={open} />;
	}
}

function Footer({ onCancelar: onCancel }: { onCancelar: () => void }) {
	const { t } = useLang();
	return (
		<DialogFooter>
			<Button size="sm" variant="outline" onClick={onCancel}>
				{t("Cancelar")}
			</Button>
		</DialogFooter>
	);
}

/** Lo más largo que puede ser (`MAX_APODO` en Rust). */
const MAX_NAME = 32;

/**
 * Con qué nombre te ven los demás equipos. Se guarda al salir del campo o con
 * Intro, y también si se cierra con algo escrito. Vacío vuelve al del sistema.
 */
function DeviceName() {
	const { t, mensaje: message } = useLang();
	const [name, setName] = useState("");
	const current = useRef("");
	const saved = useRef<string | null>(null);
	const save = useCallback(async () => {
		if (saved.current === null || current.current.trim() === saved.current) return;
		const requested = current.current;
		saved.current = requested.trim();
		try {
			const remaining = await call("transfer_name_set", { name: requested });
			saved.current = remaining;
			// Si sigue escrito lo mismo, se enseña lo que ha quedado.
			if (current.current === requested) {
				current.current = remaining;
				setName(remaining);
			}
		} catch (e) {
			toast.error(message(e));
		}
	}, [message]);
	useEffect(() => {
		let alive = true;
		call("transfer_name", {})
			.then((n) => {
				if (!alive) return;
				saved.current = n;
				current.current = n;
				setName(n);
			})
			.catch(() => {});
		return () => {
			alive = false;
			void save();
		};
	}, [save]);
	return (
		<label className="flex w-full flex-col gap-1">
			<span className="text-muted-foreground">{t("Nombre de este equipo")}</span>
			<Input
				value={name}
				maxLength={MAX_NAME}
				onChange={(e) => {
					current.current = e.target.value;
					setName(e.target.value);
				}}
				onBlur={() => void save()}
				onKeyDown={(e) => {
					if (e.key === "Enter") void save();
				}}
				className="text-xs select-text"
			/>
		</label>
	);
}

/** Nada ha llegado aún: el nombre, el QR, el código, el equipo en la red local. */
function WaitingForSender({
	estado: state,
	onCerrar: onClose,
}: {
	estado: ReceiverState;
	onCerrar: () => void;
}) {
	const { t, mensaje: message } = useLang();
	const [now, setNow] = useState(() => Date.now());
	const canShare = useIsMobile();
	useEffect(() => {
		const id = window.setInterval(() => setNow(Date.now()), 1000);
		return () => window.clearInterval(id);
	}, []);
	const share = () => {
		call("transfer_share_code", { text: state.codigoMensaje }).catch((e) =>
			toast.error(errorText(e, t, message)),
		);
	};
	const copy = () => {
		void navigator.clipboard
			.writeText(state.codigoMensaje)
			.then(() => toast.success(t("Código copiado")))
			.catch(() => {});
	};
	return (
		<>
			<DialogCuerpo>
				<div className="flex flex-col items-center gap-3 p-1">
					<DeviceName />
					<p className="text-center text-muted-foreground">
						{t(
							"En el otro equipo, abre «Enviar» y lee este QR o pega el código. Si estáis lejos, mándale el código por mensaje: vale con datos móviles.",
						)}
					</p>
					<img
						src={svgUrl(state.qr)}
						alt={t("Código QR para recibir un deck")}
						className="size-56 max-w-full rounded-xl bg-white p-1"
					/>
					<div className="flex w-full flex-col gap-1">
						<div className="flex items-center justify-between text-muted-foreground">
							<span>{t("O pega este código")}</span>
							<span className="tabular-nums">
								{t("Caduca en {tiempo}", { tiempo: countdown(state.caduca, now) })}
							</span>
						</div>
						<div className="flex items-start gap-1.5">
							<code className="max-h-20 min-w-0 flex-1 overflow-hidden rounded-lg border bg-muted/40 p-2 text-[11px] break-all select-text">
								{state.codigoMensaje}
							</code>
							<Button
								size="icon-sm"
								variant="outline"
								onClick={copy}
								aria-label={t("Copiar el código")}
							>
								<Icon icon="lucide:copy" />
							</Button>
							{canShare && (
								<Button
									size="icon-sm"
									variant="outline"
									onClick={share}
									aria-label={t("Mandar el código por otra app")}
								>
									<Icon icon="lucide:share-2" />
								</Button>
							)}
						</div>
					</div>
					<div className="flex w-full flex-col gap-1 text-muted-foreground">
						<div className="flex items-center gap-1.5">
							<Icon
								icon={state.distancia ? "lucide:globe" : "lucide:loader-2"}
								className={cn("size-3.5 shrink-0", !state.distancia && "animate-spin")}
							/>
							{state.distancia
								? t("Vale desde cualquier sitio con internet. Solo se puede usar una vez.")
								: t("Buscando internet: por ahora, el código solo vale en tu misma red.")}
						</div>
						<div className="flex items-center gap-1.5">
							<Icon
								icon={state.cerca ? "lucide:wifi" : "lucide:wifi-off"}
								className="size-3.5 shrink-0"
							/>
							{state.cerca
								? t("Visible para los equipos de tu red local.")
								: t("No visible en la red local: hace falta el QR o el código.")}
						</div>
						<p>{t("Deja esta pantalla abierta hasta que el otro equipo se conecte.")}</p>
					</div>
				</div>
			</DialogCuerpo>
			<DialogFooter>
				<Button size="sm" variant="outline" onClick={onClose}>
					{t("Cerrar")}
				</Button>
			</DialogFooter>
		</>
	);
}

/** Alguien de la red local quiere enviar: el mismo código en los dos equipos. */
function IncomingRequest({ estado: state }: { estado: ReceiverState }) {
	const { t } = useLang();
	return (
		<>
			<DialogCuerpo>
				<div className="flex flex-col items-center gap-3 p-4 text-center">
					<Icon icon="lucide:monitor-smartphone" className="size-8 text-muted-foreground" />
					<p>
						{t("«{nombre}» quiere enviarte decks.", {
							nombre: state.remoto?.apodo || state.remoto?.huella || "",
						})}
					</p>
					<div className="text-3xl font-semibold tracking-widest tabular-nums select-text">
						{formatDigits(state.cifras ?? "")}
					</div>
					<p className="text-muted-foreground">
						{t("Acéptalo solo si el otro equipo enseña este mismo código.")}
					</p>
				</div>
			</DialogCuerpo>
			<DialogFooter>
				<Button
					size="sm"
					variant="outline"
					onClick={() => void call("transfer_answer_request", { accept: false })}
				>
					{t("Rechazar")}
				</Button>
				<Button size="sm" onClick={() => void call("transfer_answer_request", { accept: true })}>
					{t("Aceptar")}
				</Button>
			</DialogFooter>
		</>
	);
}

/** La oferta: elegir qué se quiere de cada deck. */
function OfferStep({
	estado: state,
	prestados: loans,
}: {
	estado: ReceiverState;
	prestados: RefObject<ReturnDeck[]>;
}) {
	const { t, mensaje: message } = useLang();
	const [chosen, setChosen] = useState<Choice[]>(() => initialChoices(state.oferta));
	const [sending, setSending] = useState(false);
	const change = (i: number, e: Choice) => setChosen((v) => v.map((x, j) => (j === i ? e : x)));
	const ready = canRespond(state.oferta, chosen);
	const respond = async () => {
		setSending(true);
		// Si se reemplaza el deck abierto, lo pendiente se guarda antes y la
		// pantalla no lo vuelve a guardar hasta que Rust termine.
		for (const id of replacedDecks(state.oferta, chosen)) {
			const d = await lendDeck(id, { conservar: false }).catch(() => null);
			if (d) loans.current.push(d);
		}
		call("transfer_respond", { decisions: toDecisions(state.oferta, chosen) }).catch((e) => {
			for (const d of loans.current.splice(0)) void d();
			toast.error(errorText(e, t, message));
			setSending(false);
		});
	};
	return (
		<>
			<DialogCuerpo>
				<p className="p-1 text-muted-foreground">
					{t("«{nombre}» te manda estos decks. Elige qué quieres de cada uno.", {
						nombre: state.remoto?.apodo || state.remoto?.huella || "",
					})}
				</p>
				<DeckOffer oferta={state.oferta} elegidos={chosen} onCambio={change} />
				<p className="p-1 text-muted-foreground">
					{t("Si estás con datos móviles, lo que recibas gasta de tu tarifa.")}
				</p>
			</DialogCuerpo>
			<DialogFooter>
				<Button size="sm" variant="outline" onClick={() => void call("transfer_receive_cancel")}>
					{t("Cancelar")}
				</Button>
				<Button size="sm" onClick={() => void respond()} disabled={!ready || sending}>
					{anythingLeft(chosen) ? t("Recibir") : t("No recibir nada")}
				</Button>
			</DialogFooter>
		</>
	);
}

function TransferProgress({ estado: state }: { estado: ReceiverState }) {
	const { t, lang } = useLang();
	const { tactil: touch } = useFormFactor();
	const p = state.progreso;
	return (
		<div className="flex flex-col gap-1.5 p-1">
			<div className="flex items-center justify-between">
				<span className="truncate">
					{p
						? t("Recibiendo «{nombre}» ({i}/{total})", {
								nombre: p.nombre,
								i: Math.min(p.decksHechos + 1, p.decksTotal),
								total: p.decksTotal,
							})
						: t("Recibiendo…")}
				</span>
				<span className="tabular-nums text-muted-foreground">{percent(p)} %</span>
			</div>
			<Progress value={percent(p)} />
			{p && (
				<span className="tabular-nums text-muted-foreground">
					{formatBytes(p.hechos, lang)} / {formatBytes(p.total, lang)}
				</span>
			)}
			{touch && (
				<span className="text-muted-foreground">{t("Deja la app abierta hasta que termine.")}</span>
			)}
		</div>
	);
}

/** Terminó (bien, cancelado o con un fallo): el resultado y, si falta, las imágenes. */
function ReceiveResult({
	estado: state,
	onCerrar: onClose,
	onOtro: onAnother,
}: {
	estado: ReceiverState;
	onCerrar: () => void;
	onOtro: () => void;
}) {
	const { t, mensaje: message } = useLang();
	const { avance: progressValue, fallidas: failedCount, pedir: fetchNow } = useImageDownload();
	const requested = useRef(false);
	// Los decks que llegaron «solo originales» piden sus imágenes una vez.
	useEffect(() => {
		if (requested.current || state.fase !== "terminado") return;
		requested.current = true;
		const ids = state.resultados
			.filter((r) => r.estado === "hecho" && r.deckId && r.faltanImagenes > 0)
			.map((r) => r.deckId as string);
		if (ids.length > 0) fetchNow(ids);
		void import("@/features/library/store").then(({ useLibrary }) =>
			useLibrary.getState().refrescar(),
		);
	}, [state, fetchNow]);
	const open = async (r: ResultadoPasar) => {
		if (!r.deckId) return;
		try {
			await openDeck(r.deckId);
			useUi.getState().setVista("deck");
			onClose();
		} catch (e) {
			toast.error(message(e));
		}
	};
	const title =
		state.fase === "terminado"
			? t("Listo.")
			: state.fase === "cancelado"
				? t("Se ha cancelado. Lo que ya había llegado entero se ha guardado.")
				: "";
	return (
		<>
			<DialogCuerpo>
				<div className="flex flex-col gap-2 p-1">
					{title && <p className="font-medium">{title}</p>}
					{state.error && <p className="text-destructive">{errorText(state.error, t, message)}</p>}
					<Results resultados={state.resultados} onAbrir={open} />
					<ImagesProgressBar avance={progressValue} fallidas={failedCount} />
				</div>
			</DialogCuerpo>
			<DialogFooter>
				<Button size="sm" variant="outline" onClick={onClose}>
					{t("Cerrar")}
				</Button>
				<Button size="sm" onClick={onAnother}>
					{t("Recibir otro")}
				</Button>
			</DialogFooter>
		</>
	);
}
