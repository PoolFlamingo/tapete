import { getCurrentWindow } from "@tauri-apps/api/window";
import { useEffect, useRef, useState } from "react";
import { toast } from "sonner";
import { ConfirmDialog } from "@/components/confirm";
import { useLang } from "@/components/language-provider";
import { cancelJob } from "@/features/decklist/actions";
import { save as guardarPartida } from "@/features/table/connection";
import { leaveNet } from "@/features/table/net/net-connection";
import { hasPendingWork, type PendingWork, pendingItems } from "@/lib/close-guard";
import { saveNow } from "@/stores/deck-store";
import { useEditing } from "@/stores/editing-store";
import { useNet } from "@/stores/net-store";

/** Saves whatever is left of the deck (autosave waits 800 ms); `false` if it could not. */
async function saveOpenDeck(): Promise<boolean> {
	try {
		await saveNow();
		return true;
	} catch {
		return false;
	}
}

/**
 * **Closing the window**: if there is a long job running, an update downloading, something unsaved
 * in a dialog or in the card being designed, the close is held and a question is asked; with none
 * of that, the deck is saved (in case the last change did not reach autosave) and it closes.
 *
 * With the card unsaved there is one more way out: “Save and close”.
 *
 * 🛑 With a listener for `onCloseRequested`, Tauri no longer closes on its own: `destroy()` does it
 * (permission `core:window:allow-destroy` in `capabilities/default.json`; without it the window
 * could not be closed).
 */
export function ConfirmClose() {
	const { t } = useLang();
	const [pending, setPending] = useState<PendingWork | null>(null);
	// The dialog is open: another attempt to close does nothing more.
	const isOpen = useRef(false);

	useEffect(() => {
		let remove: (() => void) | null = null;
		let alive = true;
		try {
			void getCurrentWindow()
				.onCloseRequested(async (e) => {
					if (isOpen.current) {
						e.preventDefault();
						return;
					}
					const saved = await saveOpenDeck();
					await guardarPartida();
					const p = pendingItems(!saved);
					if (!hasPendingWork(p)) return;
					e.preventDefault();
					isOpen.current = true;
					setPending(p);
				})
				.then((unlisten) => {
					if (alive) remove = unlisten;
					else unlisten();
				})
				.catch(() => {});
		} catch {
			// Outside Tauri (the view in a browser): there is no window to close.
		}
		return () => {
			alive = false;
			remove?.();
		};
	}, []);

	const closeDialog = () => {
		isOpen.current = false;
		setPending(null);
	};

	const close = async () => {
		if (pending?.trabajo != null) cancelJob();
		await saveOpenDeck();
		await guardarPartida();
		// Over the network, leaving with the notice: the host hands the game over to another player
		// instead of disappearing (and the others having to wait to notice).
		if (useNet.getState().papel) await leaveNet();
		try {
			await getCurrentWindow().destroy();
		} catch {
			toast.error(t("The window could not be closed."));
		}
	};

	const reasons: string[] = [];
	if (pending?.edicion) reasons.push(t("The card you're designing has unsaved changes."));
	if (pending?.trabajo != null) {
		reasons.push(
			pending.trabajo
				? t("A job is running ({fase}).", { fase: pending.trabajo })
				: t("A job is running."),
		);
	}
	if (pending?.actualizando) reasons.push(t("An update is being downloaded or installed."));
	if (pending?.dialogoEnCurso) reasons.push(t("A process is running in an open window."));
	if (pending?.dialogoSinGuardar) reasons.push(t("An open window has unsaved changes."));
	if (pending?.partida)
		reasons.push(
			t("There's a game on the table: it will be saved and you can resume it when you come back."),
		);
	if (pending?.deck)
		reasons.push(t("The deck could not be saved: its latest changes will be lost."));

	return (
		<ConfirmDialog
			abierto={pending !== null}
			onCerrar={closeDialog}
			titulo={t("Close Tapete?")}
			descripcion={t("If you close now, this is lost or interrupted:")}
			accion={t("Close anyway")}
			destructiva
			onConfirmar={() => void close()}
			accionAlternativa={
				pending?.edicion
					? {
							texto: t("Save and close"),
							onClick: async () => {
								const ok = (await useEditing.getState().pendiente?.guardar()) ?? true;
								if (ok) await close();
								return ok;
							},
						}
					: undefined
			}
		>
			<ul className="list-disc space-y-1 pl-5 text-xs text-muted-foreground">
				{reasons.map((r) => (
					<li key={r}>{r}</li>
				))}
			</ul>
		</ConfirmDialog>
	);
}
