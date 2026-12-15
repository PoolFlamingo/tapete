import { useEffect } from "react";
import { useTransferUi } from "@/features/transfer/store";
import { call, on } from "@/lib/ipc";

/**
 * **A `.tapdeck` that another app opens with this one** (Android, “Open with…” from Files, Drive, a
 * message…). Rust (`open_file.rs`) stores the `content://` and notifies with `deck-file://opened`; if
 * the app started with that file, the screen was not listening yet and asks for it with
 * `deck_file_pending`.
 *
 * Nothing is imported without asking: the import dialog opens (the same as when receiving from
 * another device: `features/transfer/import-dialog.tsx`), which shows what it brings, asks with or
 * without proxies and, if it is already there, replace or keep both.
 */
export function useOpenDeckFile() {
	useEffect(() => {
		let alive = true;
		let unlisten: (() => void) | undefined;
		const receive = (uri: string) => useTransferUi.getState().openImport(uri);
		void on("deck-file://opened", (uri) => {
			// We already got the notification: what is stored in Rust must not be repeated.
			void call("deck_file_pending").catch(() => {});
			receive(uri);
		}).then((f) => {
			if (alive) unlisten = f;
			else f();
		});
		call("deck_file_pending")
			.then((uri) => uri && alive && receive(uri))
			.catch(() => {});
		return () => {
			alive = false;
			unlisten?.();
		};
	}, []);
}
