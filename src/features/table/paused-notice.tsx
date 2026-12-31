import { Icon } from "@/components/icon";
import { useLang } from "@/components/language-provider";
import { Button } from "@/components/ui/button";
import { useNet } from "@/stores/net-store";
import { useTable } from "@/stores/table-store";
import { perform } from "./actions";
import { isPaused } from "./pause-logic";

/**
 * **«Game paused»**, in sight for as long as it lasts: nothing can be moved, and here is the way
 * out (on the phone, the bar's button is inside the «⋯»). Above the opening hand, which covers the
 * bar, and below the connection notice. A spectator only reads it.
 */
export function PausedNotice() {
	const { t } = useLang();
	const paused = useTable((s) => isPaused(s.general));
	const watching = useNet((s) => s.role === "spectator");
	if (!paused) return null;
	return (
		<div className="pointer-events-none absolute inset-x-2 top-24 z-[8600] flex justify-center">
			<div
				role="status"
				className="pointer-events-auto flex items-center gap-2.5 rounded-xl border border-primary/60 bg-card px-2.5 py-1.5 text-xs font-medium shadow-lg"
			>
				<Icon icon="lucide:pause" className="size-4 shrink-0 text-primary" />
				{t("Game paused")}
				{!watching && (
					<Button size="xs" onClick={() => void perform({ type: "pause", value: false })}>
						<Icon icon="lucide:play" />
						{t("Resume")}
					</Button>
				)}
			</div>
		</div>
	);
}
