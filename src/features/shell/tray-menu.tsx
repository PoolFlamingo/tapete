import { useEffect, useRef } from "react";
import { useLang } from "@/components/language-provider";
import { call, on } from "@/lib/ipc";
import { useUi, type View } from "@/stores/ui-store";

/**
 * **The system tray** (`src-tauri/src/tray.rs`): gives Rust the menu texts in the current language,
 * or removes the icon with the setting off, and goes to the tab chosen in the menu. On mobile Rust
 * does nothing with it.
 */
export function TrayMenu({ onView }: { onView: (v: View) => void }) {
	const { t } = useLang();
	const enabled = useUi((s) => s.closeToTray);
	useEffect(() => {
		void call("tray_set", {
			texts: enabled
				? {
						open: t("Open Tapete"),
						table: t("Play"),
						library: t("Library"),
						deck: t("Deck"),
						design: t("Design"),
						search: t("Search"),
						exit: t("Exit Tapete"),
					}
				: null,
		}).catch(() => {});
	}, [t, enabled]);

	const go = useRef(onView);
	go.current = onView;
	useEffect(() => {
		let unlisten: (() => void) | undefined;
		let alive = true;
		void on("tray://view", (v) => go.current(v))
			.then((f) => {
				if (alive) unlisten = f;
				else f();
			})
			.catch(() => {});
		return () => {
			alive = false;
			unlisten?.();
		};
	}, []);
	return null;
}
