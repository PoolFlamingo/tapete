import { useMemo } from "react";
import type { PlayerId } from "@/bindings/PlayerId";
import { Icon } from "@/components/icon";
import { useLang } from "@/components/language-provider";
import { TapHelp } from "@/components/tap-help";

import { cn } from "@/lib/utils";
import { useTable } from "@/stores/table-store";
import { effectName } from "./combat-names";
import { commandersOf } from "./commander-damage";

/**
 * **What a player carries**, in view: poison, each commander's damage, monarch,
 * initiative, city's blessing and, with several players, the flag of whoever
 * started (rounds are counted from there). In red what already reaches the limit
 * (the engine only warns; who is out is confirmed by the person). `pequeno`: the
 * miniatures' header.
 */
export function PlayerMarks({
	player,
	small = false,
	className,
}: {
	player: PlayerId;
	small?: boolean;
	className?: string;
}) {
	const { t } = useLang();
	const j = useTable((s) => s.players[player]);
	const designations = useTable((s) => s.general?.designations);
	const first = useTable((s) => s.seats.length > 1 && s.general?.turn.first === player);
	const poisonLimit = useTable((s) => s.options?.poisonLimit ?? 10);
	const commanderLimit = useTable((s) => s.options?.commanderDamageLimit ?? 21);
	const cards = useTable((s) => s.cards);
	const names = useMemo(
		() => Object.fromEntries(commandersOf(cards).map((c) => [c.id, c.name])),
		[cards],
	);
	if (!j) return null;
	const commanders = Object.entries(j.commanderDamage).filter(([, n]) => n > 0);
	const monarch = designations?.monarch === player;
	const initiative = designations?.initiative === player;
	const blessing = designations?.blessing.includes(player) ?? false;
	const effects = j.combatEffects ?? [];
	if (
		!j.poison &&
		commanders.length === 0 &&
		!monarch &&
		!initiative &&
		!blessing &&
		!first &&
		effects.length === 0
	) {
		return null;
	}
	const icon = small ? "size-3" : "size-3.5";
	const marker = cn(
		"flex shrink-0 items-center gap-0.5 rounded-full tabular-nums",
		small ? "text-[11px]" : "bg-black/60 px-1.5 py-0.5 text-xs text-white shadow backdrop-blur-sm",
	);
	return (
		<span className={cn("flex items-center gap-1", className)}>
			{first && (
				<TapHelp help={t("First player")}>
					<span className={marker}>
						<Icon icon="lucide:flag" className={icon} />
					</span>
				</TapHelp>
			)}
			{monarch && (
				<TapHelp help={t("Monarch")}>
					<span className={cn(marker, "text-amber-300")}>
						<Icon icon="game-icons:crown" className={icon} />
					</span>
				</TapHelp>
			)}
			{initiative && (
				<TapHelp help={t("Has the initiative")}>
					<span className={cn(marker, "text-sky-300")}>
						<Icon icon="game-icons:dungeon-gate" className={icon} />
					</span>
				</TapHelp>
			)}
			{blessing && (
				<TapHelp help={t("City's blessing")}>
					<span className={cn(marker, "text-yellow-200")}>
						<Icon icon="game-icons:castle" className={icon} />
					</span>
				</TapHelp>
			)}
			{j.poison > 0 && (
				<TapHelp help={t("Poison")}>
					<span className={cn(marker, j.poison >= poisonLimit ? "text-rose-400" : "text-lime-300")}>
						<Icon icon="game-icons:poison-bottle" className={icon} />
						{j.poison}
					</span>
				</TapHelp>
			)}
			{effects.length > 0 && (
				<TapHelp
					help={effects
						.map((e) =>
							e.startsWith("~") ? `${effectName(e, t)} (${t("this turn")})` : effectName(e, t),
						)
						.join(" · ")}
				>
					<span className={cn(marker, "text-violet-300")}>
						<Icon icon="game-icons:sword-clash" className={icon} />
						{effects.length > 1 && effects.length}
					</span>
				</TapHelp>
			)}
			{commanders.map(([id, n]) => (
				<TapHelp key={id} help={t("Damage from {name}", { name: names[Number(id)] ?? "" })}>
					<span className={cn(marker, n >= commanderLimit ? "text-rose-400" : "text-orange-200")}>
						<Icon icon="game-icons:crowned-skull" className={icon} />
						{n}
					</span>
				</TapHelp>
			))}
		</span>
	);
}
