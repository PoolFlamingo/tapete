import { useState } from "react";
import type { FriendView } from "@/bindings/FriendView";
import { AdaptiveDialog } from "@/components/adaptive-dialog";
import { Icon } from "@/components/icon";
import { markForTranslation, useLang } from "@/components/language-provider";
import { Button } from "@/components/ui/button";
import {
	Dialog,
	DialogDescription,
	DialogFooter,
	DialogHeader,
	DialogTitle,
} from "@/components/ui/dialog";
import { call } from "@/lib/ipc";
import { friendName } from "@/stores/friends-store";

/**
 * **The security number** (plan D3): 12 digits derived from both people's keys, the same on both
 * devices. If they match when compared in person (or through another trusted channel), nobody has
 * got in the middle: the friend is marked “verified”. If their key changes, the app warns.
 */
export function Security({
	amigo: friend,
	abierto: isOpen,
	onCerrar: onClose,
}: {
	amigo: FriendView;
	abierto: boolean;
	onCerrar: () => void;
}) {
	const { t } = useLang();
	const mark = (verified: boolean) => {
		void call("friends_verify", { key: friend.clave, verified: verified });
		onClose();
	};
	return (
		<Dialog open={isOpen} onOpenChange={(o) => !o && onClose()}>
			<AdaptiveDialog compacto className="sm:max-w-sm" cambiosSinGuardar={false}>
				<DialogHeader>
					<DialogTitle>{t("Safety number")}</DialogTitle>
					<DialogDescription>
						{t(
							"Compare it in person or through another channel you trust. If it's the same on both devices, nobody is reading your messages along the way.",
						)}
					</DialogDescription>
				</DialogHeader>
				<div className="rounded-lg border p-3 text-center font-mono text-xl tracking-widest select-text">
					{friend.numeroSeguridad}
				</div>
				{friend.verificado && (
					<p className="flex items-center gap-1.5 text-xs text-emerald-600 dark:text-emerald-400">
						<Icon icon="lucide:shield-check" className="size-4" />
						{t("You've already checked it.")}
					</p>
				)}
				<DialogFooter>
					{friend.verificado || friend.claveCambio ? (
						<Button size="sm" variant="outline" onClick={() => mark(false)}>
							{t("Remove the mark")}
						</Button>
					) : (
						<Button size="sm" variant="outline" onClick={onClose}>
							{t("Not now")}
						</Button>
					)}
					<Button size="sm" onClick={() => mark(true)}>
						{t("It matches")}
					</Button>
				</DialogFooter>
			</AdaptiveDialog>
		</Dialog>
	);
}

const REASONS = [
	["spam", markForTranslation("Spam")],
	["abuse", markForTranslation("Insults or harassment")],
	["impersonation", markForTranslation("Impersonating someone else")],
	["cheating", markForTranslation("Cheating")],
	["other", markForTranslation("Other reason")],
] as const;

/** Reporting someone: a reason and, optionally, a note (the messages are never sent). */
export function ReportDialog({
	amigo: friend,
	abierto: isOpen,
	onCerrar: onClose,
	onError,
}: {
	amigo: FriendView;
	abierto: boolean;
	onCerrar: () => void;
	onError: (e: unknown) => void;
}) {
	const { t } = useLang();
	const [reason, setReason] = useState<string>("abuse");
	const [note, setNote] = useState("");
	const [busy, setBusy] = useState(false);
	const send = async () => {
		setBusy(true);
		try {
			await call("friends_report", {
				key: friend.clave,
				reason: reason,
				note: note.trim() || null,
			});
			onClose();
		} catch (e) {
			onError(e);
		} finally {
			setBusy(false);
		}
	};
	return (
		<Dialog open={isOpen} onOpenChange={(o) => !o && onClose()}>
			<AdaptiveDialog compacto className="sm:max-w-sm">
				<DialogHeader>
					<DialogTitle>{t("Report {apodo}", { apodo: friendName(friend) })}</DialogTitle>
					<DialogDescription>
						{t(
							"Whoever runs the server reviews it. Your messages aren't sent: if you want to show one, paste it into the note.",
						)}
					</DialogDescription>
				</DialogHeader>
				<div className="flex flex-col gap-1 text-xs" role="radiogroup">
					{REASONS.map(([id, text]) => (
						<label key={id} className="flex min-h-9 items-center gap-2">
							<input
								type="radio"
								name="motivo"
								value={id}
								checked={reason === id}
								onChange={() => setReason(id)}
							/>
							{t(text)}
						</label>
					))}
					<textarea
						value={note}
						maxLength={2000}
						onChange={(e) => setNote(e.target.value)}
						placeholder={t("Note (optional)")}
						aria-label={t("Note (optional)")}
						className="mt-1 min-h-20 rounded-md border bg-transparent p-2 text-xs select-text"
					/>
				</div>
				<DialogFooter>
					<Button size="sm" variant="outline" onClick={onClose}>
						{t("Cancel")}
					</Button>
					<Button size="sm" variant="destructive" disabled={busy} onClick={() => void send()}>
						{t("Report")}
					</Button>
				</DialogFooter>
			</AdaptiveDialog>
		</Dialog>
	);
}
