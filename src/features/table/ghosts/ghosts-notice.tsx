import { useEffect, useRef, useState } from "react";
import { toast } from "sonner";
import type { Event } from "@/bindings/Event";
import { Icon } from "@/components/icon";
import { useLang } from "@/components/language-provider";
import { useTable } from "@/stores/table-store";
import { useUi } from "@/stores/ui-store";
import { useScreen } from "../screen";
import { allGhostsOut } from "./attack";
import { ghostTurnsText } from "./texts";

/** How long what they did stays on the screen, in ms. */
const NOTICE_MS = 4500;

/** The last event, if it is a turn the ghosts have just played without attacking the player. */
function quietTurn(log: readonly Event[]): Event | null {
	const ev = log[log.length - 1];
	const c = ev?.change;
	if (!ev || c?.type !== "action" || c.ghosts?.type !== "turn") return null;
	return c.ghosts.attacks?.length ? null : ev;
}

/**
 * **What the ghosts have just done**, for a moment, when nobody attacks the player: the turn goes
 * on by itself and without this their side would only change. If they attack, the combat panel says
 * it. It does not show on opening the table or on undoing, and it takes no taps. Lands and mana rocks
 * are not told, and it can be turned off (`ghostsNotice`): the log has it all.
 */
export function GhostsNotice() {
	const { t } = useLang();
	const last = useTable((s) => quietTurn(s.log));
	const seen = useRef(last === null ? -1 : Number(last.seq));
	const [shown, setShown] = useState<Event | null>(null);
	const wanted = useUi((s) => s.table.ghostsNotice);
	// On a phone sideways, after their side: what is told is there to be seen.
	const sideEnd = useScreen((s) => s.ghostSideEnd);
	useEffect(() => {
		if (last === null || Number(last.seq) <= seen.current) return setShown(null);
		seen.current = Number(last.seq);
		setShown(last);
		const id = window.setTimeout(() => setShown(null), NOTICE_MS);
		return () => window.clearTimeout(id);
	}, [last]);
	if (!wanted || shown?.change.type !== "action") return null;
	const text = ghostTurnsText(shown.change.ghosts, useTable.getState(), t, { mana: false });
	if (!text) return null;
	return (
		<div
			className="pointer-events-none absolute inset-x-2 top-[32%] z-[7100] flex justify-center"
			style={sideEnd ? { left: sideEnd + 8 } : undefined}
		>
			<div className="flex max-w-full animate-in items-start gap-2 rounded-xl border bg-black/80 px-3 py-2 text-xs text-white shadow-2xl fade-in sm:max-w-md">
				<Icon icon="game-icons:ghost" className="size-4 shrink-0" />
				<span className="line-clamp-4 min-w-0">{text}</span>
			</div>
		</div>
	);
}

/** With every ghost out, ending the game is proposed (once each time it happens). */
export function GhostsOut() {
	const { t } = useLang();
	const out = useTable((s) => s.general?.end == null && allGhostsOut(s));
	useEffect(() => {
		if (!out) return;
		toast(t("All the ghosts are out. End the game?"), {
			id: "ghosts-out",
			duration: Number.POSITIVE_INFINITY,
			action: {
				label: t("End the game"),
				onClick: () => useScreen.getState().open({ kind: "finish" }),
			},
			cancel: { label: t("Keep playing"), onClick: () => {} },
		});
		return () => void toast.dismiss("ghosts-out");
	}, [out, t]);
	return null;
}
