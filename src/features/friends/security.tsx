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
 * **El número de seguridad** (plan D3): 12 cifras sacadas de las claves de los dos, iguales en
 * los dos equipos. Si coinciden al compararlas en persona (o por otro canal de confianza), nadie
 * se ha metido en medio: el amigo queda «verificado». Si su clave cambia, la app avisa.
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
					<DialogTitle>{t("Número de seguridad")}</DialogTitle>
					<DialogDescription>
						{t(
							"Comparadlo en persona o por otro medio de confianza. Si es el mismo en los dos equipos, nadie lee vuestros mensajes por el camino.",
						)}
					</DialogDescription>
				</DialogHeader>
				<div className="rounded-lg border p-3 text-center font-mono text-xl tracking-widest select-text">
					{friend.numeroSeguridad}
				</div>
				{friend.verificado && (
					<p className="flex items-center gap-1.5 text-xs text-emerald-600 dark:text-emerald-400">
						<Icon icon="lucide:shield-check" className="size-4" />
						{t("Ya lo comprobaste.")}
					</p>
				)}
				<DialogFooter>
					{friend.verificado || friend.claveCambio ? (
						<Button size="sm" variant="outline" onClick={() => mark(false)}>
							{t("Quitar la marca")}
						</Button>
					) : (
						<Button size="sm" variant="outline" onClick={onClose}>
							{t("Ahora no")}
						</Button>
					)}
					<Button size="sm" onClick={() => mark(true)}>
						{t("Coincide")}
					</Button>
				</DialogFooter>
			</AdaptiveDialog>
		</Dialog>
	);
}

const REASONS = [
	["spam", markForTranslation("Mensajes no deseados")],
	["abuse", markForTranslation("Insultos o acoso")],
	["impersonation", markForTranslation("Se hace pasar por otra persona")],
	["cheating", markForTranslation("Hace trampas")],
	["other", markForTranslation("Otro motivo")],
] as const;

/** Denunciar a alguien: motivo y, si se quiere, una nota (nunca se mandan los mensajes). */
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
					<DialogTitle>{t("Denunciar a {apodo}", { apodo: friendName(friend) })}</DialogTitle>
					<DialogDescription>
						{t(
							"Lo revisa quien lleva el servidor. Tus mensajes no se mandan: si quieres enseñar uno, pégalo en la nota.",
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
						placeholder={t("Nota (opcional)")}
						aria-label={t("Nota (opcional)")}
						className="mt-1 min-h-20 rounded-md border bg-transparent p-2 text-xs select-text"
					/>
				</div>
				<DialogFooter>
					<Button size="sm" variant="outline" onClick={onClose}>
						{t("Cancelar")}
					</Button>
					<Button size="sm" variant="destructive" disabled={busy} onClick={() => void send()}>
						{t("Denunciar")}
					</Button>
				</DialogFooter>
			</AdaptiveDialog>
		</Dialog>
	);
}
