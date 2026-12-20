import { useEffect, useId, useState } from "react";
import { Icon } from "@/components/icon";
import { useLang } from "@/components/language-provider";
import { Switch } from "@/components/ui/switch";
import { call } from "@/lib/ipc";
import { useUi } from "@/stores/ui-store";

/** **System tray** (desktop only): whether closing the window leaves the app there. */
export function TraySettings() {
	const { t } = useLang();
	const id = useId();
	const enabled = useUi((s) => s.closeToTray);
	const [available, setAvailable] = useState(true);
	useEffect(() => {
		call("tray_available")
			.then((a) => setAvailable(a ?? true))
			.catch(() => {});
	}, []);
	return (
		<div className="flex flex-col gap-2 rounded-lg border p-2.5">
			<span className="flex items-center gap-2 text-xs font-medium">
				<Icon icon="lucide:panel-bottom" className="size-3.5" />
				{t("System tray")}
			</span>
			<div className="flex items-center justify-between gap-2.5">
				<label htmlFor={id} className="text-xs text-muted-foreground">
					{t(
						"Closing the window leaves Tapete open in the system tray. To close it completely, use “Exit Tapete” in the icon's menu.",
					)}
				</label>
				<Switch
					id={id}
					checked={enabled}
					onCheckedChange={(v) => useUi.getState().setPreference("closeToTray", v)}
				/>
			</div>
			{enabled && !available && (
				<p className="text-[11px] text-amber-600 dark:text-amber-400">
					{t("This desktop doesn't show tray icons, so closing the window closes Tapete.")}
				</p>
			)}
		</div>
	);
}
