import { useCallback, useEffect, useMemo, useState } from "react";
import { toast } from "sonner";
import type { DestinoPasar } from "@/bindings/DestinoPasar";
import type { ModoPaquete } from "@/bindings/ModoPaquete";
import type { PackageInfo } from "@/bindings/PackageInfo";
import type { SenderState } from "@/bindings/SenderState";
import { Icon } from "@/components/icon";
import { useLang } from "@/components/language-provider";
import { Button } from "@/components/ui/button";
import { Checkbox } from "@/components/ui/checkbox";
import { DialogCuerpo, DialogFooter } from "@/components/ui/dialog";
import { Input } from "@/components/ui/input";
import { Progress } from "@/components/ui/progress";
import { ScrollArea } from "@/components/ui/scroll-area";
import { useLibrary } from "@/features/library/store";
import { useFormFactor } from "@/lib/form-factor";
import { call } from "@/lib/ipc";
import { cancelScan, isScannerAvailable, openCameraSettings, scanQr } from "@/lib/scanner";
import { cn } from "@/lib/utils";
import {
	errorText,
	formatBytes,
	formatDigits,
	isSenderBusy,
	looksLikeDeckCode,
	packageSize,
	percent,
} from "./logic";
import { ModePicker, Results } from "./parts";
import { useNearbyDevices, useSender } from "./state";

/**
 * **“Send”**: which decks, in which mode and to whom: one of the devices on the local network or
 * the “Receive” code (pasted or read from the QR). Then, what is happening. On leaving, whatever
 * was in progress is cancelled.
 */
export function SendPanel({
	idsIniciales: initialIds,
	onCerrar: onClose,
}: {
	idsIniciales: string[];
	onCerrar: () => void;
}) {
	const { t, mensaje: message } = useLang();
	const decks = useLibrary((s) => s.decks);
	const [ids, setIds] = useState<string[]>(initialIds);
	const [mode, setMode] = useState<ModoPaquete>("optimizado");
	const [info, setInfo] = useState<Record<string, PackageInfo>>({});
	const [code, setCode] = useState("");
	const [codeError, setCodeError] = useState<string | null>(null);
	const [first, setFirst] = useState<SenderState | null>(null);
	const [sending, setSending] = useState(false);
	const [scanning, setScanning] = useState(false);
	const [hasScanner, setHasScanner] = useState(false);
	const [searchError, setSearchError] = useState<string | null>(null);
	const eventName = useSender();
	// The last event stays in the hook: “Send more” sets it aside to choose again, and the next send
	// brings a new one.
	const [dismissed, setDismissed] = useState<SenderState | null>(null);
	const sender = (eventName !== dismissed ? eventName : null) ?? first;
	const nearby = useNearbyDevices();

	useEffect(() => {
		if (!decks)
			void useLibrary
				.getState()
				.cargar()
				.catch(() => {});
	}, [decks]);

	useEffect(() => {
		void isScannerAvailable().then(setHasScanner);
	}, []);

	// The list of local network devices, while you are here.
	useEffect(() => {
		call("transfer_sender_forget").catch(() => {});
		call("transfer_nearby_search").catch((e) => setSearchError(errorText(e, t, message)));
		return () => {
			void call("transfer_nearby_stop").catch(() => {});
			void call("transfer_send_cancel").catch(() => {});
			void cancelScan();
		};
		// Only on opening and closing the screen.
	}, []);

	// How much each chosen deck weighs and whether it has proxies.
	useEffect(() => {
		let alive = true;
		for (const id of ids) {
			if (info[id]) continue;
			call("deck_package_info", { id })
				.then((i) => alive && setInfo((m) => ({ ...m, [id]: i })))
				.catch(() => {});
		}
		return () => {
			alive = false;
		};
	}, [ids, info]);

	const chosen = useMemo(() => (decks ?? []).filter((d) => ids.includes(d.id)), [decks, ids]);
	const hasProxies = ids.some((id) => info[id]?.proxies);
	const sizeLabel = ids.reduce(
		(n, id) => n + packageSize(info[id], hasProxies ? mode : "sinProxies"),
		0,
	);

	const runSearch = useCallback(
		async (destination: DestinoPasar) => {
			setSending(true);
			try {
				await call("transfer_send", {
					destination: destination,
					decks: ids,
					mode: hasProxies ? mode : "sinProxies",
				});
				setFirst(await call("transfer_sender_state"));
			} catch (e) {
				toast.error(errorText(e, t, message));
			} finally {
				setSending(false);
			}
		},
		[ids, mode, hasProxies, t, message],
	);

	const sendCode = useCallback(
		async (text: string) => {
			setCodeError(null);
			try {
				await call("transfer_code_check", { text: text });
			} catch (e) {
				setCodeError(errorText(e, t, message));
				return;
			}
			await runSearch({ tipo: "codigo", texto: text });
		},
		[runSearch, t, message],
	);

	const scan = async () => {
		setScanning(true);
		try {
			const r = await scanQr();
			if (r.tipo === "leido") {
				setCode(r.texto);
				if (ids.length > 0) await sendCode(r.texto);
			} else if (r.tipo === "sin-permiso") {
				toast.error(t("No permission to use the camera."), {
					action: { label: t("Settings"), onClick: () => void openCameraSettings() },
				});
			}
		} finally {
			setScanning(false);
		}
	};

	if (sender) {
		return (
			<SenderView
				estado={sender}
				onCerrar={onClose}
				onOtro={() => {
					void call("transfer_sender_forget").catch(() => {});
					setDismissed(eventName);
					setFirst(null);
				}}
			/>
		);
	}

	const toggle = (id: string) =>
		setIds((v) => (v.includes(id) ? v.filter((x) => x !== id) : [...v, id]));
	const allowed = ids.length > 0 && !sending;
	return (
		<>
			<DialogCuerpo>
				<div className="flex flex-col gap-3 p-1">
					<FilterBlock titulo={t("Which decks")}>
						{decks === null ? (
							<Icon icon="lucide:loader-2" className="size-4 animate-spin text-muted-foreground" />
						) : decks.length === 0 ? (
							<p className="text-muted-foreground">{t("You don't have any decks yet.")}</p>
						) : (
							<ScrollArea className="rounded-lg border" viewportClassName="max-h-44">
								<ul className="flex flex-col gap-0.5 p-1">
									{decks.map((d) => (
										<li key={d.id}>
											<label className="flex min-h-7 cursor-pointer items-center gap-2 rounded-md px-1.5 py-1 hover:bg-accent">
												<Checkbox
													checked={ids.includes(d.id)}
													onCheckedChange={() => toggle(d.id)}
												/>
												<span className="min-w-0 flex-1 truncate">{d.name}</span>
												<span className="shrink-0 text-muted-foreground">
													{t("{n} cards", { n: d.cardCount })}
												</span>
											</label>
										</li>
									))}
								</ul>
							</ScrollArea>
						)}
						{chosen.length > 0 && (
							<p className="text-muted-foreground">
								{t("{n} decks selected", { n: chosen.length })} ·{" "}
								{hasProxies && mode === "optimizado" ? "≈ " : ""}
								{formatBytes(sizeLabel)}
							</p>
						)}
					</FilterBlock>

					{hasProxies && (
						<FilterBlock titulo={t("How to send it")}>
							<ModePicker
								modo={mode}
								onCambio={setMode}
								sinProxies={t(
									"Only the original cards go: your own linked ones become their card and the receiver downloads the images.",
								)}
							/>
						</FilterBlock>
					)}

					<FilterBlock titulo={t("Nearby devices")}>
						{nearby.length === 0 && searchError ? (
							<p className="text-muted-foreground">{searchError}</p>
						) : nearby.length === 0 ? (
							<p className="flex items-center gap-1.5 text-muted-foreground">
								<Icon icon="lucide:loader-2" className="size-3.5 animate-spin" />
								{t("Searching… The other device must have “Receive” open on the same network.")}
							</p>
						) : (
							<ul className="flex flex-col gap-1">
								{nearby.map((c) => (
									<li key={c.id}>
										<Button
											variant="outline"
											className="h-auto min-h-9 w-full justify-start gap-2 px-2.5 py-1.5 text-xs"
											disabled={!allowed}
											onClick={() => void runSearch({ tipo: "cerca", id: c.id })}
										>
											<Icon icon="lucide:monitor-smartphone" className="size-4" />
											<span className="min-w-0 flex-1 truncate text-left">
												{c.apodo || t("Unnamed device")}
											</span>
											<span className="text-muted-foreground">{c.huella}</span>
										</Button>
									</li>
								))}
							</ul>
						)}
					</FilterBlock>

					<FilterBlock titulo={t("Or with the “Receive” code")}>
						<p className="text-muted-foreground">
							{t(
								'Works even if you\'re far apart or on mobile data: ask the other person to open "Receive" and send you their code.',
							)}
						</p>
						<div className="flex items-start gap-1.5">
							<Input
								value={code}
								onChange={(e) => {
									setCode(e.target.value);
									setCodeError(null);
								}}
								placeholder="PBD1-…"
								className="min-w-0 flex-1 font-mono text-xs select-text"
								autoCapitalize="off"
								autoCorrect="off"
								spellCheck={false}
								aria-invalid={!!codeError}
							/>
							{hasScanner && (
								<Button
									size="icon-sm"
									variant="outline"
									onClick={() => void scan()}
									disabled={scanning || ids.length === 0}
									aria-label={t("Scan a QR code")}
								>
									<Icon icon="lucide:scan-line" />
								</Button>
							)}
							<Button
								size="sm"
								onClick={() => void sendCode(code)}
								disabled={!allowed || !looksLikeDeckCode(code)}
							>
								<Icon icon="lucide:send" />
								{t("Send")}
							</Button>
						</div>
						{codeError && <p className="text-destructive">{codeError}</p>}
						{!codeError && code.trim() !== "" && !looksLikeDeckCode(code) && (
							<p className="text-amber-500">{t("The “Receive” code starts with PBD1-.")}</p>
						)}
					</FilterBlock>
				</div>
			</DialogCuerpo>
			<DialogFooter>
				<Button size="sm" variant="outline" onClick={onClose}>
					{t("Close")}
				</Button>
			</DialogFooter>
		</>
	);
}

function FilterBlock({ titulo: title, children }: { titulo: string; children: React.ReactNode }) {
	return (
		<div className="flex flex-col gap-1.5">
			<span className="text-[10px] font-semibold tracking-widest text-muted-foreground uppercase">
				{title}
			</span>
			{children}
		</div>
	);
}

/** The send in progress, from connecting until it ends. */
function SenderView({
	estado: state,
	onCerrar: onClose,
	onOtro: onAnother,
}: {
	estado: SenderState;
	onCerrar: () => void;
	onOtro: () => void;
}) {
	const { t, mensaje: message, lang } = useLang();
	const { tactil: touch } = useFormFactor();
	const en = isSenderBusy(state);
	const who = state.remoto?.apodo || state.remoto?.huella || t("the other device");
	const p = state.progreso;
	return (
		<>
			<DialogCuerpo>
				<div className="flex flex-col gap-2 p-1">
					{state.fase === "conectando" && (
						<>
							<WaitingNotice texto={t("Connecting…")} />
							<p className="text-center text-muted-foreground">
								{t(
									'It can take a moment on mobile data. The other device must have the app open on "Receive".',
								)}
							</p>
						</>
					)}
					{state.fase === "esperandoAceptacion" && (
						<div className="flex flex-col items-center gap-2 p-3 text-center">
							<p>{t("Waiting for it to be accepted on the other device.")}</p>
							<div className="text-3xl font-semibold tracking-widest tabular-nums select-text">
								{formatDigits(state.cifras ?? "")}
							</div>
							<p className="text-muted-foreground">{t("It has to show this same code.")}</p>
						</div>
					)}
					{state.fase === "esperandoRespuesta" && (
						<WaitingNotice
							texto={t("Waiting for “{nombre}” to choose what to take…", { nombre: who })}
						/>
					)}
					{state.fase === "preparando" && (
						<div className="flex flex-col gap-1.5">
							<div className="flex items-center justify-between">
								<span className="truncate">
									{p
										? t("Preparing “{nombre}” ({i}/{total})", {
												nombre: p.nombre,
												i: Math.min(p.decksHechos + 1, p.decksTotal),
												total: p.decksTotal,
											})
										: t("Getting ready…")}
								</span>
								<span className="tabular-nums text-muted-foreground">{percent(p)} %</span>
							</div>
							<Progress value={percent(p)} />
						</div>
					)}
					{state.fase === "enviando" && (
						<div className="flex flex-col gap-1.5">
							<div className="flex items-center justify-between">
								<span className="truncate">
									{p
										? t("Sending “{nombre}” ({i}/{total})", {
												nombre: p.nombre,
												i: Math.min(p.decksHechos + 1, p.decksTotal),
												total: p.decksTotal,
											})
										: t("Sending…")}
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
								<span className="text-muted-foreground">
									{t("Keep the app open until it finishes.")}
								</span>
							)}
						</div>
					)}
					{state.fase === "terminado" && <p className="font-medium">{t("Done.")}</p>}
					{state.fase === "cancelado" && (
						<p className="font-medium">
							{t("Cancelled. Whatever had already arrived in full was saved on the other device.")}
						</p>
					)}
					{state.error && <p className="text-destructive">{errorText(state.error, t, message)}</p>}
					<Results resultados={state.resultados} />
				</div>
			</DialogCuerpo>
			<DialogFooter>
				{en ? (
					<Button size="sm" variant="outline" onClick={() => void call("transfer_send_cancel")}>
						{t("Cancel")}
					</Button>
				) : (
					<>
						<Button size="sm" variant="outline" onClick={onClose}>
							{t("Close")}
						</Button>
						<Button size="sm" onClick={onAnother}>
							{state.fase === "terminado" ? t("Send more") : t("Back")}
						</Button>
					</>
				)}
			</DialogFooter>
		</>
	);
}

function WaitingNotice({ texto: text }: { texto: string }) {
	return (
		<div className={cn("flex flex-col items-center gap-2 p-4 text-center")}>
			<Icon icon="lucide:loader-2" className="size-5 animate-spin text-muted-foreground" />
			<p>{text}</p>
		</div>
	);
}
