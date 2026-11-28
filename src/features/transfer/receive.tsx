import { type RefObject, useCallback, useEffect, useRef, useState } from "react";
import { toast } from "sonner";
import type { AppError } from "@/bindings/AppError";
import type { ReceiverState } from "@/bindings/ReceiverState";
import type { TransferResult } from "@/bindings/TransferResult";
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

/** An SVG from Rust, as an image (no painting of foreign HTML). */
export function svgUrl(svg: string): string {
	return `data:image/svg+xml;utf8,${encodeURIComponent(svg)}`;
}

/**
 * **“Receive”**: opens the waiting mode (Rust: `transfer_receive_open`), shows the QR and the code,
 * lets you accept whoever arrives over the local network, shows the offer to choose from and
 * follows what is received. On leaving, the mode is closed (cutting off whatever was in progress).
 */
export function ReceivePanel({ onClose }: { onClose: () => void }) {
	const { t, message } = useLang();
	const [failure, setFailure] = useState<string | null>(null);
	// What `transfer_receive_open` answers is valid until the first event arrives (which can be lost
	// if it is emitted before listening starts).
	const [first, setFirst] = useState<ReceiverState | null>(null);
	const eventName = useReceiver();
	// “Receive another” sets aside the last event (the “finished” one): otherwise it would keep
	// overriding what `transfer_receive_open` answers.
	const [dismissed, setDismissed] = useState<ReceiverState | null>(null);
	const state = (eventName !== dismissed ? eventName : null) ?? first;
	// The open deck that is going to be replaced, lent to Rust until it finishes.
	const loans = useRef<ReturnDeck[]>([]);
	const giveBack = useCallback(() => {
		for (const d of loans.current.splice(0)) void d();
	}, []);
	const phase = state?.phase;
	useEffect(() => {
		if (phase !== "offer" && phase !== "receiving") giveBack();
	}, [phase, giveBack]);
	useEffect(() => giveBack, [giveBack]);

	const open = useCallback(() => {
		setFailure(null);
		setDismissed(eventName);
		setFirst(null);
		call("transfer_receive_open")
			.then(setFirst)
			.catch((e) => {
				// It was closed before it finished opening: it is not a failure.
				if ((e as AppError | undefined)?.code !== "Cancelled") setFailure(errorText(e, t, message));
			});
	}, [t, message, eventName]);

	// On entering, it opens; on leaving, it closes (and whatever there was is cut off).
	useEffect(() => {
		open();
		return () => {
			void call("transfer_receive_close").catch(() => {});
		};
		// Only on mount and unmount.
	}, []);

	if (failure) {
		return (
			<>
				<DialogCuerpo>
					<p className="p-1 text-destructive">{failure}</p>
				</DialogCuerpo>
				<DialogFooter>
					<Button size="sm" variant="outline" onClick={onClose}>
						{t("Close")}
					</Button>
					<Button size="sm" onClick={open}>
						{t("Try again")}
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
					{t("Getting ready…")}
				</div>
			</DialogCuerpo>
		);
	}
	switch (state.phase) {
		case "waiting":
			return <WaitingForSender state={state} onClose={onClose} />;
		case "expired":
			return (
				<>
					<DialogCuerpo>
						<p className="p-1">{t("The code has expired.")}</p>
					</DialogCuerpo>
					<DialogFooter>
						<Button size="sm" variant="outline" onClick={onClose}>
							{t("Close")}
						</Button>
						<Button size="sm" onClick={open}>
							{t("New code")}
						</Button>
					</DialogFooter>
				</>
			);
		case "pendingRequest":
			return <IncomingRequest state={state} />;
		case "connected":
			return (
				<>
					<DialogCuerpo>
						<div className="flex flex-col items-center gap-2 p-6 text-center">
							<Icon icon="lucide:loader-2" className="size-5 animate-spin text-muted-foreground" />
							<p>
								{t("Connected to “{nombre}”. Waiting for the decks…", {
									nombre: state.remote?.nickname || state.remote?.fingerprint || "",
								})}
							</p>
						</div>
					</DialogCuerpo>
					<Footer onCancel={() => void call("transfer_receive_cancel")} />
				</>
			);
		case "offer":
			return <OfferStep state={state} lent={loans} />;
		case "receiving":
			return (
				<>
					<DialogCuerpo>
						<TransferProgress state={state} />
						<Results results={state.results} />
					</DialogCuerpo>
					<Footer onCancel={() => void call("transfer_receive_cancel")} />
				</>
			);
		default:
			return <ReceiveResult state={state} onClose={onClose} onOther={open} />;
	}
}

function Footer({ onCancel }: { onCancel: () => void }) {
	const { t } = useLang();
	return (
		<DialogFooter>
			<Button size="sm" variant="outline" onClick={onCancel}>
				{t("Cancel")}
			</Button>
		</DialogFooter>
	);
}

/** The longest it can be (`MAX_NICKNAME` in Rust). */
const MAX_NAME = 32;

/**
 * The name other devices see you with. Saved on leaving the field or with Enter, and also if it is
 * closed with something typed. Empty goes back to the system one.
 */
function DeviceName() {
	const { t, message } = useLang();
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
			// If the same thing is still typed, what ended up saved is shown.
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
			<span className="text-muted-foreground">{t("This device's name")}</span>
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

/** Nothing has arrived yet: the name, the QR, the code, the device on the local network. */
function WaitingForSender({ state, onClose }: { state: ReceiverState; onClose: () => void }) {
	const { t, message } = useLang();
	const [now, setNow] = useState(() => Date.now());
	const canShare = useIsMobile();
	useEffect(() => {
		const id = window.setInterval(() => setNow(Date.now()), 1000);
		return () => window.clearInterval(id);
	}, []);
	const share = () => {
		call("transfer_share_code", { text: state.messageCode }).catch((e) =>
			toast.error(errorText(e, t, message)),
		);
	};
	const copy = () => {
		void navigator.clipboard
			.writeText(state.messageCode)
			.then(() => toast.success(t("Code copied")))
			.catch(() => {});
	};
	return (
		<>
			<DialogCuerpo>
				<div className="flex flex-col items-center gap-3 p-1">
					<DeviceName />
					<p className="text-center text-muted-foreground">
						{t(
							'On the other device, open "Send" and scan this QR or paste the code. If you\'re far apart, send the code by message: it works over mobile data.',
						)}
					</p>
					<img
						src={svgUrl(state.qr)}
						alt={t("QR code to receive a deck")}
						className="size-56 max-w-full rounded-xl bg-white p-1"
					/>
					<div className="flex w-full flex-col gap-1">
						<div className="flex items-center justify-between text-muted-foreground">
							<span>{t("Or paste this code")}</span>
							<span className="tabular-nums">
								{t("Expires in {tiempo}", { tiempo: countdown(state.expires, now) })}
							</span>
						</div>
						<div className="flex items-start gap-1.5">
							<code className="max-h-20 min-w-0 flex-1 overflow-hidden rounded-lg border bg-muted/40 p-2 text-[11px] break-all select-text">
								{state.messageCode}
							</code>
							<Button
								size="icon-sm"
								variant="outline"
								onClick={copy}
								aria-label={t("Copy the code")}
							>
								<Icon icon="lucide:copy" />
							</Button>
							{canShare && (
								<Button
									size="icon-sm"
									variant="outline"
									onClick={share}
									aria-label={t("Send the code with another app")}
								>
									<Icon icon="lucide:share-2" />
								</Button>
							)}
						</div>
					</div>
					<div className="flex w-full flex-col gap-1 text-muted-foreground">
						<div className="flex items-center gap-1.5">
							<Icon
								icon={state.remoteCapable ? "lucide:globe" : "lucide:loader-2"}
								className={cn("size-3.5 shrink-0", !state.remoteCapable && "animate-spin")}
							/>
							{state.remoteCapable
								? t("Works from anywhere with internet. It can only be used once.")
								: t("Looking for internet: for now, the code only works on your own network.")}
						</div>
						<div className="flex items-center gap-1.5">
							<Icon
								icon={state.nearby ? "lucide:wifi" : "lucide:wifi-off"}
								className="size-3.5 shrink-0"
							/>
							{state.nearby
								? t("Visible to the devices on your local network.")
								: t("Not visible on the local network: the QR or the code is needed.")}
						</div>
						<p>{t("Keep this screen open until the other device connects.")}</p>
					</div>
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

/** Someone on the local network wants to send: the same code on both devices. */
function IncomingRequest({ state }: { state: ReceiverState }) {
	const { t } = useLang();
	return (
		<>
			<DialogCuerpo>
				<div className="flex flex-col items-center gap-3 p-4 text-center">
					<Icon icon="lucide:monitor-smartphone" className="size-8 text-muted-foreground" />
					<p>
						{t("“{nombre}” wants to send you decks.", {
							nombre: state.remote?.nickname || state.remote?.fingerprint || "",
						})}
					</p>
					<div className="text-3xl font-semibold tracking-widest tabular-nums select-text">
						{formatDigits(state.digits ?? "")}
					</div>
					<p className="text-muted-foreground">
						{t("Accept only if the other device shows this same code.")}
					</p>
				</div>
			</DialogCuerpo>
			<DialogFooter>
				<Button
					size="sm"
					variant="outline"
					onClick={() => void call("transfer_answer_request", { accept: false })}
				>
					{t("Decline")}
				</Button>
				<Button size="sm" onClick={() => void call("transfer_answer_request", { accept: true })}>
					{t("OK##accept")}
				</Button>
			</DialogFooter>
		</>
	);
}

/** The offer: choose what you want of each deck. */
function OfferStep({
	state,
	lent: loans,
}: {
	state: ReceiverState;
	lent: RefObject<ReturnDeck[]>;
}) {
	const { t, message } = useLang();
	const [chosen, setChosen] = useState<Choice[]>(() => initialChoices(state.offer));
	const [sending, setSending] = useState(false);
	const change = (i: number, e: Choice) => setChosen((v) => v.map((x, j) => (j === i ? e : x)));
	const ready = canRespond(state.offer, chosen);
	const respond = async () => {
		setSending(true);
		// If the open deck is replaced, pending changes are saved first and the screen does not save it
		// again until Rust finishes.
		for (const id of replacedDecks(state.offer, chosen)) {
			const d = await lendDeck(id, { keepExisting: false }).catch(() => null);
			if (d) loans.current.push(d);
		}
		call("transfer_respond", { decisions: toDecisions(state.offer, chosen) }).catch((e) => {
			for (const d of loans.current.splice(0)) void d();
			toast.error(errorText(e, t, message));
			setSending(false);
		});
	};
	return (
		<>
			<DialogCuerpo>
				<p className="p-1 text-muted-foreground">
					{t("“{nombre}” is sending you these decks. Choose what you want from each.", {
						nombre: state.remote?.nickname || state.remote?.fingerprint || "",
					})}
				</p>
				<DeckOffer offer={state.offer} chosen={chosen} onChange={change} />
				<p className="p-1 text-muted-foreground">
					{t("If you're on mobile data, what you receive counts against your plan.")}
				</p>
			</DialogCuerpo>
			<DialogFooter>
				<Button size="sm" variant="outline" onClick={() => void call("transfer_receive_cancel")}>
					{t("Cancel")}
				</Button>
				<Button size="sm" onClick={() => void respond()} disabled={!ready || sending}>
					{anythingLeft(chosen) ? t("Receive") : t("Receive nothing")}
				</Button>
			</DialogFooter>
		</>
	);
}

function TransferProgress({ state }: { state: ReceiverState }) {
	const { t, lang } = useLang();
	const { touch } = useFormFactor();
	const p = state.progress;
	return (
		<div className="flex flex-col gap-1.5 p-1">
			<div className="flex items-center justify-between">
				<span className="truncate">
					{p
						? t("Receiving “{nombre}” ({i}/{total})", {
								nombre: p.name,
								i: Math.min(p.decksDone + 1, p.decksTotal),
								total: p.decksTotal,
							})
						: t("Receiving…")}
				</span>
				<span className="tabular-nums text-muted-foreground">{percent(p)} %</span>
			</div>
			<Progress value={percent(p)} />
			{p && (
				<span className="tabular-nums text-muted-foreground">
					{formatBytes(p.doneCount, lang)} / {formatBytes(p.total, lang)}
				</span>
			)}
			{touch && (
				<span className="text-muted-foreground">{t("Keep the app open until it finishes.")}</span>
			)}
		</div>
	);
}

/** Finished (well, cancelled or with a failure): the result and, if missing, the images. */
function ReceiveResult({
	state,
	onClose,
	onOther: onAnother,
}: {
	state: ReceiverState;
	onClose: () => void;
	onOther: () => void;
}) {
	const { t, message } = useLang();
	const { progress: progressValue, failed: failedCount, request: fetchNow } = useImageDownload();
	const requested = useRef(false);
	// The decks that arrived as “originals only” request their images once.
	useEffect(() => {
		if (requested.current || state.phase !== "finished") return;
		requested.current = true;
		const ids = state.results
			.filter((r) => r.state === "done" && r.deckId && r.missingImages > 0)
			.map((r) => r.deckId as string);
		if (ids.length > 0) fetchNow(ids);
		void import("@/features/library/store").then(({ useLibrary }) =>
			useLibrary.getState().refresh(),
		);
	}, [state, fetchNow]);
	const open = async (r: TransferResult) => {
		if (!r.deckId) return;
		try {
			await openDeck(r.deckId);
			useUi.getState().setView("deck");
			onClose();
		} catch (e) {
			toast.error(message(e));
		}
	};
	const title =
		state.phase === "finished"
			? t("Done.")
			: state.phase === "cancelled"
				? t("Cancelled. Whatever had already arrived in full was saved.")
				: "";
	return (
		<>
			<DialogCuerpo>
				<div className="flex flex-col gap-2 p-1">
					{title && <p className="font-medium">{title}</p>}
					{state.error && <p className="text-destructive">{errorText(state.error, t, message)}</p>}
					<Results results={state.results} onOpen={open} />
					<ImagesProgressBar progress={progressValue} failed={failedCount} />
				</div>
			</DialogCuerpo>
			<DialogFooter>
				<Button size="sm" variant="outline" onClick={onClose}>
					{t("Close")}
				</Button>
				<Button size="sm" onClick={onAnother}>
					{t("Receive another")}
				</Button>
			</DialogFooter>
		</>
	);
}
