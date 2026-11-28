import { Icon } from "@/components/icon";
import { useLang } from "@/components/language-provider";
import { Button } from "@/components/ui/button";
import { WithTooltip } from "@/components/ui/with-tooltip";
import {
	closeWindow,
	isMac,
	minimizeWindow,
	toggleFullscreen,
	useAppWindow,
} from "@/lib/app-window";

/**
 * **Minimize, leave full screen and close**, at the end of the top bar. In full screen the system
 * hides its own and without this there would be no way to close or minimize with the mouse (like
 * the VS Code bar).
 *
 * It only exists while full screen lasts: it takes no room on the bar the rest of the time and
 * comes in with a short fade (no jumps on pressing F11). On macOS they are not painted: its full
 * screen already brings down the system buttons. “Close” asks to close and `ConfirmClose` decides
 * (saves and, if something is in progress, asks), like the system's X.
 */
export function WindowControls() {
	const { t } = useLang();
	const isFullscreen = useAppWindow((s) => s.completa);
	if (!isFullscreen || isMac()) return null;
	return (
		<div className="flex items-center gap-0.5 border-l pl-2 duration-150 animate-in fade-in-0 slide-in-from-right-2 motion-reduce:animate-none">
			<WithTooltip content={t("Minimize")}>
				<Button
					size="icon-sm"
					variant="ghost"
					onClick={() => void minimizeWindow()}
					aria-label={t("Minimize")}
				>
					<Icon icon="lucide:minus" className="size-4" />
				</Button>
			</WithTooltip>
			<WithTooltip content={t("Exit full screen (F11)")}>
				<Button
					size="icon-sm"
					variant="ghost"
					onClick={() => void toggleFullscreen()}
					aria-label={t("Exit full screen (F11)")}
				>
					<Icon icon="lucide:minimize" className="size-4" />
				</Button>
			</WithTooltip>
			<WithTooltip content={t("Close")}>
				<Button
					size="icon-sm"
					variant="ghost"
					onClick={() => void closeWindow()}
					aria-label={t("Close")}
					className="hover:bg-destructive hover:text-white dark:hover:bg-destructive"
				>
					<Icon icon="lucide:x" className="size-4" />
				</Button>
			</WithTooltip>
		</div>
	);
}
