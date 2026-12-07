import { useState } from "react";
import { Icon } from "@/components/icon";
import { useLang } from "@/components/language-provider";
import { MenuSheet } from "@/components/menu-sheet";
import { Popover, PopoverContent, PopoverTrigger } from "@/components/ui/popover";
import { ScrollArea } from "@/components/ui/scroll-area";
import { cn } from "@/lib/utils";
import { useTable } from "@/stores/table-store";
import { signed } from "./life-delta";
import { isPartial, useLifeHistory } from "./life-history";

/** The changes of one player's life, the latest on top, and where the list starts. */
export function LifeHistoryList({ player }: { player: number }) {
	const { t } = useLang();
	const entries = useLifeHistory((s) => s.byPlayer[player]);
	const since = useLifeHistory((s) => s.since);
	const players = useTable((s) => s.players);
	const life = useTable((s) => {
		const j = s.players[player];
		const team = j?.team != null ? s.general?.teams.find((x) => x.id === j.team) : undefined;
		return team?.sharedLife ?? j?.life ?? null;
	});
	const list = [...(entries ?? [])].reverse();
	return (
		<div className="flex flex-col gap-1 text-xs">
			<p className="px-1 text-muted-foreground">
				{t("Now: {life}", { life: life ?? "?" })}
				{isPartial(since) && ` · ${t("Since turn {n}", { n: since ?? 1 })}`}
			</p>
			{list.length === 0 && (
				<p className="p-2 text-center text-muted-foreground">{t("No changes yet.")}</p>
			)}
			<ul className="flex flex-col gap-0.5">
				{list.map((e) => (
					<li
						key={e.seq + ":" + e.total}
						className="flex items-center gap-2 rounded px-1.5 py-1 hover:bg-muted/60"
					>
						<span className="w-9 shrink-0 text-[10px] text-muted-foreground tabular-nums">
							{e.turn !== null ? t("T{n}", { n: e.turn }) : ""}
						</span>
						<span className="min-w-0 flex-1 truncate">
							{e.actor !== null ? (players[e.actor]?.name ?? "?") : t("The table")}
						</span>
						<span
							className={cn(
								"w-10 text-right font-semibold tabular-nums",
								e.delta < 0 ? "text-rose-400" : "text-emerald-400",
							)}
						>
							{signed(e.delta)}
						</span>
						<span className="w-10 text-right tabular-nums">{e.total}</span>
					</li>
				))}
			</ul>
		</div>
	);
}

/**
 * Wraps a life number: tapping it shows how it got there, in a popover. (On the phone the
 * number opens the life screen, which has its own history button: `LifeHistorySheet`.)
 */
export function LifeHistory({
	player,
	children,
}: {
	player: number;
	children: React.ReactElement;
}) {
	const { t } = useLang();
	const name = useTable((s) => s.players[player]?.name ?? "");
	return (
		<Popover>
			<PopoverTrigger asChild>{children}</PopoverTrigger>
			<PopoverContent className="w-72 p-2" side="top" align="end">
				<p className="px-1 pb-1 text-xs font-medium">{t("Life of {name}", { name })}</p>
				<ScrollArea className="max-h-72" viewportClassName="max-h-72">
					<LifeHistoryList player={player} />
				</ScrollArea>
			</PopoverContent>
		</Popover>
	);
}

/** The sheet of the life screen (phone): the history of whoever is chosen. */
export function LifeHistorySheet({
	open,
	onClose,
	seats,
}: {
	open: boolean;
	onClose: () => void;
	seats: number[];
}) {
	const { t } = useLang();
	const players = useTable((s) => s.players);
	const [who, setWho] = useState<number | null>(null);
	const current = who ?? seats[0] ?? null;
	return (
		<MenuSheet isOpen={open} onClose={onClose} title={t("Life history")}>
			<div className="flex flex-wrap gap-1 pb-2">
				{seats.map((id) => (
					<button
						key={id}
						type="button"
						aria-pressed={current === id}
						onClick={() => setWho(id)}
						className={cn(
							"min-h-9 rounded-full border px-3 text-xs",
							current === id ? "border-primary bg-primary/15" : "bg-muted/40",
						)}
					>
						<Icon icon="game-icons:hearts" className="mr-1 inline size-3.5" />
						{players[id]?.name ?? "?"}
					</button>
				))}
			</div>
			{current !== null && <LifeHistoryList player={current} />}
		</MenuSheet>
	);
}
