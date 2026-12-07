import { useEffect, useState } from "react";
import { useLang } from "@/components/language-provider";
import { Button } from "@/components/ui/button";
import { useNet } from "@/stores/net-store";
import { useReplay } from "@/stores/replay-store";
import { useTable } from "@/stores/table-store";
import { useUi } from "@/stores/ui-store";
import { perform } from "./actions";
import { onEffect } from "./effects";

const SHOWN_MS = 3000;

/**
 * **«Wait!»**: when another player casts something or puts an ability on the stack, the rest see a
 * big button for 3 s that sends the quick notice `wait`, without opening any dialog. It is only
 * online, never for spectators, and it is turned off in Settings › Game table (groups that talk
 * by voice). The stack is also what says «Respond» in the bar: this is the same moment.
 */
export function WaitPrompt() {
	const { t } = useLang();
	const enabled = useUi((s) => s.table.waitButton);
	const online = useNet((s) => s.role === "host" || s.role === "player");
	const replaying = useReplay((s) => s.isActive !== null);
	// A new object each time: the same player casting again restarts the 3 s.
	const [by, setBy] = useState<{ player: number } | null>(null);
	const on = enabled && online && !replaying;
	useEffect(() => {
		if (!on) return;
		return onEffect((e) => {
			if (e.kind !== "stack" || e.player === useTable.getState().me) return;
			setBy({ player: e.player });
		});
	}, [on]);
	useEffect(() => {
		if (by === null) return;
		const id = setTimeout(() => setBy(null), SHOWN_MS);
		return () => clearTimeout(id);
	}, [by]);
	if (!on || by === null) return null;
	return (
		<div className="absolute inset-x-0 bottom-40 z-[7000] mx-auto w-fit">
			<Button
				size="lg"
				className="h-14 px-8 text-lg font-bold shadow-2xl"
				onClick={() => {
					setBy(null);
					void perform({ type: "quickNotice", kind: "wait" });
				}}
			>
				{t("Wait!")}
			</Button>
		</div>
	);
}
