import { useEffect } from "react";
import { toast } from "sonner";
import type { CardId } from "@/bindings/CardId";
import type { CardView } from "@/bindings/CardView";
import { Icon } from "@/components/icon";
import { standaloneTranslation as t, useLang } from "@/components/language-provider";
import { ContextMenuItem } from "@/components/ui/context-menu";
import { useNet } from "@/stores/net-store";
import { useReplay } from "@/stores/replay-store";
import { useTable } from "@/stores/table-store";
import { actionTargets } from "./actions";
import { attackRemoved, dives, divingIsPlayed, surfacedBy } from "./diving";
import { cardNames } from "./event-texts";
import { setDiving } from "./linked/operations";
import { actingSeat } from "./turn-control-logic";

/**
 * «Dive» / «Surface», for all the chosen cards. In the card's menu only when it is played in this
 * game (some card dives or makes others dive); `always`, in the submenu of the counters.
 */
export function DiveItem({ c, always = false }: { c: CardView; always?: boolean }) {
	const { t } = useLang();
	const played = useTable((s) => always || divingIsPlayed(s.cards));
	const on = dives(c);
	if (!played || (!on && !c.origin?.info.isCreature)) return null;
	return (
		<ContextMenuItem onSelect={() => void setDiving(actionTargets(c.id), !on)}>
			<Icon icon={on ? "lucide:waves-arrow-up" : "lucide:waves-arrow-down"} />
			{on ? t("Bring to the surface") : t("Dive")}
		</ContextMenuItem>
	);
}

/** How long a notice stays: it can be corrected from it. */
const NOTICE_MS = 9_000;

/**
 * Says which of my creatures have come to the surface, and lets it be corrected; and, when I take
 * off by hand the attack of one that dives, asks whether it dealt its damage.
 */
export function useDivingWatcher() {
	useEffect(
		() =>
			useTable.subscribe((s, prev) => {
				if (s.version !== prev.version + 1 || !prev.isActive || s.me !== prev.me) return;
				if (useReplay.getState().isActive || useNet.getState().role === "spectator") return;
				const ev = s.log.at(-1);
				if (!ev || ev === prev.log.at(-1)) return;
				const mine = actingSeat(s);
				const names = (ids: CardId[]) => cardNames(s, ids, t, false);
				const up = surfacedBy(ev, prev, s, mine);
				if (up.length > 0) {
					toast.info(t("Combat damage dealt, no longer diving: {cards}", { cards: names(up) }), {
						duration: NOTICE_MS,
						action: { label: t("Still diving"), onClick: () => void setDiving(up, true) },
					});
				}
				const asked = attackRemoved(ev, prev, s, mine);
				if (asked.length > 0) {
					toast(t("Did it deal combat damage? {cards}", { cards: names(asked) }), {
						duration: NOTICE_MS,
						action: {
							label: t("Yes, it surfaces"),
							onClick: () => void setDiving(asked, false),
						},
					});
				}
			}),
		[],
	);
}
