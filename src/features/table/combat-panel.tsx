import { useEffect, useMemo, useState } from "react";
import { Icon } from "@/components/icon";
import { useLang } from "@/components/language-provider";
import { Button } from "@/components/ui/button";
import { useTable } from "@/stores/table-store";
import { perform } from "./actions";
import { attackersAt, attackSignature, damageOf } from "./combat-logic";

/**
 * **What is coming** (the defender's side of the attack in one gesture). When creatures attack
 * me, a small panel that does not block anything says how much would be received (the sum
 * of their power, and how much of it is from commanders), lets me take off what I block and
 * «Receive» sends it: `life` and, for each commander, `commanderDamage` (the engine takes life
 * off with that one too, so `life` is only the rest). The screen only suggests; the number is
 * whatever I put. Another player's arrows are theirs: they remove them, not me (the
 * engine only removes one's own), so after receiving, the panel just stays dismissed until
 * the attackers change.
 *
 * On the attacker's side, a chip with a button to end the combat (remove one's arrows).
 */
export function CombatPanel() {
	const { t } = useLang();
	const me = useTable((s) => s.me);
	const arrows = useTable((s) => s.general?.arrows);
	const cards = useTable((s) => s.cards);
	const players = useTable((s) => s.players);
	const [blocked, setBlocked] = useState(0);
	const [dismissed, setDismissed] = useState<string | null>(null);
	const attackers = useMemo(
		() => (me === null || !arrows ? [] : attackersAt(arrows, cards, me)),
		[arrows, cards, me],
	);
	const signature = attackSignature(attackers);
	// A new set of attackers is a new combat: the blocked count starts again.
	useEffect(() => {
		setBlocked(0);
		if (signature === "") setDismissed(null);
	}, [signature]);
	const mine = useMemo(() => {
		if (me === null || !arrows) return [];
		const targets = new Set<number>();
		for (const f of arrows) {
			if (f.kind === "attack" && f.ofPlayer === me && f.to.type === "player" && f.to.id !== me)
				targets.add(f.to.id);
		}
		return [...targets];
	}, [arrows, me]);
	const damage = damageOf(attackers, blocked);
	const receive = async () => {
		if (me === null) return;
		setDismissed(signature);
		if (damage.life > 0) await perform({ type: "life", player: me, delta: -damage.life });
		for (const c of damage.commanders) {
			await perform({ type: "commanderDamage", player: me, commander: c.id, delta: c.damage });
		}
	};
	const showDefender = attackers.length > 0 && dismissed !== signature;
	if (!showDefender && mine.length === 0) return null;
	return (
		<div className="pointer-events-none absolute bottom-28 left-3 z-[7000] flex max-w-[calc(100%-1.5rem)] flex-col items-start gap-1.5">
			{showDefender && (
				<div className="pointer-events-auto flex flex-wrap items-center gap-2 rounded-xl border border-rose-500/60 bg-card px-2.5 py-1.5 text-xs shadow-lg">
					<Icon icon="game-icons:crossed-swords" className="size-4 shrink-0 text-rose-400" />
					<span className="font-semibold tabular-nums">
						{damage.fromCommanders > 0
							? t("Incoming: {n} ({k} from commanders)", {
									n: damage.total,
									k: damage.fromCommanders,
								})
							: t("Incoming: {n}", { n: damage.total })}
					</span>
					<span className="flex items-center gap-1">
						<span className="text-muted-foreground">{t("Blocked")}</span>
						<Button
							size="icon-sm"
							variant="outline"
							aria-label={t("Block less")}
							disabled={blocked <= 0}
							onClick={() => setBlocked((b) => Math.max(0, b - 1))}
						>
							−
						</Button>
						<span className="w-5 text-center tabular-nums">{blocked}</span>
						<Button
							size="icon-sm"
							variant="outline"
							aria-label={t("Block more")}
							onClick={() => setBlocked((b) => b + 1)}
						>
							+
						</Button>
					</span>
					<Button size="sm" onClick={() => void receive()}>
						{t("Receive##combat")}
					</Button>
				</div>
			)}
			{mine.length > 0 && (
				<div className="pointer-events-auto flex items-center gap-2 rounded-xl border bg-card px-2.5 py-1.5 text-xs shadow-lg">
					<Icon icon="game-icons:on-target" className="size-4 shrink-0 text-primary" />
					<span>
						{t("You are attacking {name}", {
							name: mine.map((id) => players[id]?.name ?? "?").join(", "),
						})}
					</span>
					<Button
						size="sm"
						variant="outline"
						onClick={() => void perform({ type: "removeArrows", from: null })}
					>
						{t("End combat")}
					</Button>
				</div>
			)}
		</div>
	);
}
