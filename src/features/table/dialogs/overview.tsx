import { useMemo } from "react";
import { useShallow } from "zustand/react/shallow";
import { AdaptiveDialog } from "@/components/adaptive-dialog";
import { Icon } from "@/components/icon";
import { useLang } from "@/components/language-provider";
import {
	Dialog,
	DialogBody,
	DialogDescription,
	DialogHeader,
	DialogTitle,
} from "@/components/ui/dialog";
import { useTable } from "@/stores/table-store";
import { damageMatrix } from "../overview-logic";
import { PlayerMarks } from "../player-marks";
import { useScreen } from "../screen";

const close = () => useScreen.getState().open(null);

/**
 * **The table overview**: for each player their life, poison, cards in hand and library, the
 * commander damage they have received from each one and what they carry (monarch, initiative…).
 * Everything comes from the view, the same numbers as each board; one block per player so that
 * it fits on a phone without scrolling sideways.
 */
export function OverviewDialog() {
	const { t } = useLang();
	const seats = useTable(useShallow((s) => s.seats));
	const players = useTable((s) => s.players);
	const cards = useTable((s) => s.cards);
	const zones = useTable((s) => s.zones);
	const teams = useTable((s) => s.general?.teams);
	const matrix = useMemo(() => damageMatrix(players, seats, cards), [players, seats, cards]);
	return (
		<Dialog open onOpenChange={(o) => !o && close()}>
			<AdaptiveDialog className="sm:max-w-xl" unsavedChanges={false}>
				<DialogHeader>
					<DialogTitle>{t("Table overview")}</DialogTitle>
					<DialogDescription>
						{t("Life, poison, cards and commander damage of every player.")}
					</DialogDescription>
				</DialogHeader>
				<DialogBody>
					<div className="flex flex-col gap-2 p-1">
						{seats.map((id) => {
							const j = players[id];
							if (!j) return null;
							const team = j.team != null ? teams?.find((x) => x.id === j.team) : undefined;
							const life = team?.sharedLife ?? j.life;
							const received = Object.entries(matrix[id] ?? {});
							return (
								<div
									key={id}
									className="flex min-w-0 flex-col gap-1.5 rounded-lg border bg-muted/30 p-2"
									style={{ borderLeft: `4px solid ${j.color}` }}
								>
									<div className="flex min-w-0 items-center gap-2">
										{j.eliminated && (
											<Icon icon="game-icons:death-skull" className="size-4 shrink-0" />
										)}
										<span className="min-w-0 flex-1 truncate text-sm font-semibold">{j.name}</span>
									</div>
									<div className="grid grid-cols-4 gap-1.5 text-center">
										<Stat
											icon="game-icons:hearts"
											label={t("Life")}
											value={life}
											danger={life <= 10}
										/>
										<Stat
											icon="game-icons:poison-bottle"
											label={t("Poison")}
											value={j.poison}
											danger={j.poison >= 5}
										/>
										<Stat
											icon="game-icons:card-play"
											label={t("Hand##overview")}
											value={zones[`${id}:hand`]?.count ?? 0}
										/>
										<Stat
											icon="game-icons:bookshelf"
											label={t("Library")}
											value={zones[`${id}:library`]?.count ?? 0}
										/>
									</div>
									{received.length > 0 && (
										<div className="flex flex-wrap gap-1 text-[11px]">
											{received.map(([from, n]) => (
												<span
													key={from}
													className="flex items-center gap-1 rounded-full bg-black/30 px-2 py-0.5"
												>
													<Icon icon="game-icons:crown" className="size-3" />
													{t("{n} from {name}", { n, name: players[Number(from)]?.name ?? "?" })}
												</span>
											))}
										</div>
									)}
									<PlayerMarks player={id} small />
								</div>
							);
						})}
					</div>
				</DialogBody>
			</AdaptiveDialog>
		</Dialog>
	);
}

function Stat({
	icon,
	label,
	value,
	danger = false,
}: {
	icon: string;
	label: string;
	value: number;
	danger?: boolean;
}) {
	return (
		<span
			className="flex min-w-0 flex-col items-center leading-tight"
			role="group"
			aria-label={`${label}: ${value}`}
		>
			<Icon icon={icon} className="size-3.5 text-muted-foreground" />
			<span
				className={
					danger
						? "text-base font-bold text-rose-400 tabular-nums"
						: "text-base font-bold tabular-nums"
				}
			>
				{value}
			</span>
			<span className="max-w-full truncate text-[10px] text-muted-foreground">{label}</span>
		</span>
	);
}
