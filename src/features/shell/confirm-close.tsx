import { getCurrentWindow } from "@tauri-apps/api/window";
import { useEffect, useRef, useState } from "react";
import { toast } from "sonner";
import { ConfirmDialog } from "@/components/confirm";
import { useLang } from "@/components/language-provider";
import { cancelJob } from "@/features/decklist/actions";
import { save as saveGame } from "@/features/table/connection";
import { leaveNet } from "@/features/table/net/net-connection";
import { hasPendingWork, type PendingWork, pendingItems } from "@/lib/close-guard";
import { call, on } from "@/lib/ipc";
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

/** Closes the window for good, and the app with it. */
async function destroyWindow(): Promise<void> {
	await getCurrentWindow().destroy();
}

/**
 * **Closing the window** leaves the app in the system tray (Settings > “System tray”, `tray.rs`): it
 * saves and hides, without asking, because nothing is interrupted.
 *
 * **Closing for good** (“Exit” in the tray menu, or the window without a tray): if there is a long job running, an update downloading, something unsaved
 * in a dialog or in the card being designed, the close is held and a question is asked; with none
 * of that, the deck is saved (in case the last change did not reach autosave) and it closes.
 *
 * With the card unsaved there is one more way out: “Save and close”.
 *
 * 🛑 With a listener for `onCloseRequested`, Tauri no longer closes on its own: `destroy()` does it
 * (permission `core:window:allow-destroy` in `capabilities/default.json`; without it the window
 * could not be closed). And the first thing the listener does is answer `app_close_seen`: if a hung
 * web view cannot, Rust closes on its own (`lifecycle.rs`).
 */
export function ConfirmClose() {
	const { t } = useLang();
	const [pending, setPending] = useState<PendingWork | null>(null);
	// The dialog is open: another attempt to close does nothing more.
	const isOpen = useRef(false);

	useEffect(() => {
		const unlisten: (() => void)[] = [];
		let alive = true;
		const keep = (f: () => void) => {
			if (alive) unlisten.push(f);
			else f();
		};
		// “Exit” in the tray menu: the window may be hidden, so it is only shown if there is
		// something to ask.
		void on("tray://exit", async () => {
			void call("app_close_seen").catch(() => {});
			if (!isOpen.current) {
				const saved = await saveOpenDeck();
				await saveGame();
				const p = pendingItems(!saved);
				if (!hasPendingWork(p)) {
					await destroyWindow();
					return;
				}
				isOpen.current = true;
				setPending(p);
			}
			await call("tray_show").catch(() => {});
		})
			.then(keep)
			.catch(() => {});
		try {
			void getCurrentWindow()
				.onCloseRequested(async (e) => {
					// First of all: the screen is alive. Without this answer Rust closes by itself
					// after a few seconds (a hung web view must not leave a window nobody can close).
					void call("app_close_seen").catch(() => {});
					if (isOpen.current) {
						e.preventDefault();
						return;
					}
					const saved = await saveOpenDeck();
					await saveGame();
					// Rust says whether it was hidden: not with the setting off, nor on a desktop
					// that shows no tray icons.
					if (await call("tray_hide").catch(() => false)) {
						e.preventDefault();
						return;
					}
					const p = pendingItems(!saved);
					if (!hasPendingWork(p)) return;
					e.preventDefault();
					isOpen.current = true;
					setPending(p);
				})
				.then(keep)
				.catch(() => {});
		} catch {
			// Outside Tauri (the view in a browser): there is no window to close.
		}
		return () => {
			alive = false;
			for (const f of unlisten) f();
		};
	}, []);

	const closeDialog = () => {
		isOpen.current = false;
		setPending(null);
	};

	const close = async () => {
		if (pending?.job != null) cancelJob();
		await saveOpenDeck();
		await saveGame();
		// Over the network, leaving with the notice: the host hands the game over to another player
		// instead of disappearing (and the others having to wait to notice).
		if (useNet.getState().role) await leaveNet();
		try {
			await destroyWindow();
		} catch {
			toast.error(t("The window could not be closed."));
		}
	};

	const reasons: string[] = [];
	if (pending?.edition) reasons.push(t("The card you're designing has unsaved changes."));
	if (pending?.job != null) {
		reasons.push(
			pending.job
				? t("A job is running ({phase}).", { phase: pending.job })
				: t("A job is running."),
		);
	}
	if (pending?.updating) reasons.push(t("An update is being downloaded or installed."));
	if (pending?.dialogInProgress) reasons.push(t("A process is running in an open window."));
	if (pending?.dialogUnsaved) reasons.push(t("An open window has unsaved changes."));
	if (pending?.game)
		reasons.push(
			t("There's a game on the table: it will be saved and you can resume it when you come back."),
		);
	if (pending?.deck)
		reasons.push(t("The deck could not be saved: its latest changes will be lost."));

	return (
		<ConfirmDialog
			isOpen={pending !== null}
			onClose={closeDialog}
			title={t("Close Tapete?")}
			description={t("If you close now, this is lost or interrupted:")}
			action={t("Close anyway")}
			destructive
			onConfirm={() => void close()}
			alternativeAction={
				pending?.edition
					? {
							text: t("Save and close"),
							onClick: async () => {
								const ok = (await useEditing.getState().pending?.save()) ?? true;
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
