import { useState } from "react";
import { Icon } from "@/components/icon";
import { useLang } from "@/components/language-provider";
import { Button } from "@/components/ui/button";
import { useFormFactor } from "@/lib/form-factor";
import { useNet } from "@/stores/net-store";
import { useReplay } from "@/stores/replay-store";
import { useTable } from "@/stores/table-store";
import { isAttackWaiting } from "../ghosts/attack";
import * as op from "../operations";
import { controlledTurn, turnTakenFromMe } from "../turn-control-logic";

/**
 * **"Pass turn"** on mobile: a round button at the top right, only on my turn
 * (not during the mulligan, nor spectating, nor in a replay). It is the same
 * `Action::PassTurn` as always.
 */
export function PassTurnButton() {
	const { t } = useLang();
	// Mine, or someone else's that I control (Mindslaver, Emrakul).
	const isMyTurn = useTable(
		(s) =>
			(s.me !== null && s.general?.turn.active === s.me && !turnTakenFromMe(s)) ||
			controlledTurn(s) !== null,
	);
	const mulligan = useTable((s) => s.general?.mulligan != null);
	const looking = useNet((s) => s.role === "spectator");
	const replaying = useReplay((s) => s.isActive !== null);
	const attackWaiting = useTable((s) => isAttackWaiting(s.general));
	if (!isMyTurn || mulligan || looking || replaying) return null;
	return (
		<Button
			size="icon"
			onClick={() => void op.passTurn()}
			aria-label={attackWaiting ? t("My turn") : t("Pass turn")}
			// The height of the top bar (which is compact): larger, it ate into the battlefield.
			className="absolute top-1 right-1 z-[7200] size-11 rounded-full shadow-xl"
			data-tutorial="table-pass"
		>
			<Icon icon="lucide:skip-forward" className="size-5" />
		</Button>
	);
}

/**
 * **"Rotate your phone"**: the table is played in landscape. In portrait a
 * notice appears on top, dismissed with a tap; the orientation is not locked
 * (the rest of the app does work in portrait). It does not appear during the
 * mulligan: the opening hand looks fine upright.
 */
export function RotateNotice() {
	const { t } = useLang();
	const { horizontal } = useFormFactor();
	const mulligan = useTable((s) => s.general?.mulligan != null);
	const [hidden, setHidden] = useState(false);
	if (horizontal || hidden || mulligan) return null;
	return (
		<div className="absolute inset-x-3 top-1/3 z-[9500] flex flex-col items-center gap-3 rounded-2xl border border-white/15 bg-black/85 p-5 text-center text-white shadow-2xl">
			<Icon icon="lucide:smartphone" className="size-12 rotate-90" />
			<p className="text-base font-semibold">{t("Rotate your phone")}</p>
			<p className="text-xs text-white/70">
				{t(
					"The table is played in landscape: it looks better and the hand and the battlefield fit.",
				)}
			</p>
			<Button variant="secondary" onClick={() => setHidden(true)}>
				{t("Continue in portrait")}
			</Button>
		</div>
	);
}
