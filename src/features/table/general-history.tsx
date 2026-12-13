import { useCallback, useEffect, useMemo, useState } from "react";
import { toast } from "sonner";
import type { Format } from "@/bindings/Format";
import type { GameRow } from "@/bindings/GameRow";
import type { HistoryPlayer } from "@/bindings/HistoryPlayer";
import { AdaptiveDialog } from "@/components/adaptive-dialog";
import { ConfirmDialog } from "@/components/confirm";
import { SelectField } from "@/components/fields";
import { Icon } from "@/components/icon";
import { useLang } from "@/components/language-provider";
import { LoadState } from "@/components/load-state";
import { Button } from "@/components/ui/button";
import { Dialog, DialogDescription, DialogHeader, DialogTitle } from "@/components/ui/dialog";
import { Input } from "@/components/ui/input";
import { ScrollArea } from "@/components/ui/scroll-area";
import { WithTooltip } from "@/components/ui/with-tooltip";
import { winRate } from "@/features/library/deck-games";
import { useDateFormat } from "@/features/library/parts";
import { call } from "@/lib/ipc";
import { useDeckName } from "@/lib/use-deck-name";
import { cn } from "@/lib/utils";
import { WIN_METHODS } from "./dialogs/finish";
import { formatDuration } from "./game-end-logic";
import {
	EMPTY_FILTER,
	filterGames,
	type HistoryFilter,
	hasFilter,
	MAX_ROW_SEATS,
	type OutcomeFilter,
} from "./history-logic";
import { viewHistoryReplay } from "./replay";

/** How many games are requested each time. */
const PAGE_SIZE = 100;

/**
 * **The general history** (J1): all finished games, from all decks, with the
 * deck and game list each seat brought (the N cards chosen when the deck has
 * more than fit). It is filtered by text, result and format; from here you can
 * watch the replay or delete the game. Rust paginates; the filters apply to what
 * is already loaded.
 */
export function GeneralHistoryDialog({
	isOpen,
	onClose,
}: {
	isOpen: boolean;
	onClose: () => void;
}) {
	const { t, message: errorMessage } = useLang();
	const formatDate = useDateFormat();
	const [rows, setRows] = useState<GameRow[] | null>(null);
	const [total, setTotal] = useState(0);
	const [wins, setWins] = useState(0);
	const [loading, setLoading] = useState(false);
	const [error, setError] = useState<unknown>(null);
	const [filter, setFilter] = useState<HistoryFilter>(EMPTY_FILTER);
	const [toDelete, setToDelete] = useState<string | null>(null);

	const load = useCallback(
		async (start: number) => {
			setLoading(true);
			setError(null);
			try {
				const h = await call("all_games", { limit: PAGE_SIZE, from: start });
				setRows((old) => (start === 0 ? h.rows : [...(old ?? []), ...h.rows]));
				setTotal(h.total);
				setWins(h.wins);
			} catch (e) {
				// The first page, in its place (with "Retry"); the others, a notice.
				if (start === 0) setError(e);
				else toast.error(errorMessage(e));
			} finally {
				setLoading(false);
			}
		},
		[errorMessage],
	);
	useEffect(() => {
		if (!isOpen) return;
		setRows(null);
		setFilter(EMPTY_FILTER);
		void load(0);
	}, [isOpen, load]);

	const visibleItems = useMemo(() => filterGames(rows ?? [], filter), [rows, filter]);
	const remaining = rows !== null && rows.length < total;

	return (
		<Dialog open={isOpen} onOpenChange={(o) => !o && onClose()}>
			<AdaptiveDialog className="max-w-3xl" data-tutorial="table-history">
				<DialogHeader>
					<DialogTitle>{t("Game history")}</DialogTitle>
					<DialogDescription>
						{t("All your finished games, with the deck and the play list of each seat.")}
					</DialogDescription>
				</DialogHeader>
				<div className="flex flex-wrap items-center gap-2">
					<div className="relative min-w-48 flex-1">
						<Icon
							icon="lucide:search"
							className="pointer-events-none absolute top-1/2 left-2 size-3.5 -translate-y-1/2 text-muted-foreground"
						/>
						<Input
							value={filter.text}
							onChange={(e) => setFilter({ ...filter, text: e.target.value })}
							placeholder={t("Search by deck, list, player or note…")}
							aria-label={t("Search by deck, list, player or note…")}
							className="h-7 pl-7 text-xs"
						/>
					</div>
					<SelectField<OutcomeFilter>
						value={filter.result}
						onChange={(result) => setFilter({ ...filter, result: result })}
						width="w-48"
						ariaLabel={t("Result")}
						options={[
							{ value: "all", label: t("All results") },
							{ value: "won", label: t("Wins") },
							{ value: "lost", label: t("Losses") },
						]}
					/>
					<SelectField<Format | "all">
						value={filter.format}
						onChange={(format) => setFilter({ ...filter, format: format })}
						width="w-44"
						ariaLabel={t("Format")}
						options={[
							{ value: "all", label: t("All formats") },
							{ value: "commander", label: "Commander" },
							{ value: "constructed", label: t("60 cards") },
							{ value: "limited", label: t("Limited") },
							{ value: "free", label: t("Free") },
						]}
					/>
				</div>
				{rows === null ? (
					<LoadState error={error} onRetry={() => void load(0)} className="h-56" />
				) : total === 0 ? (
					<p className="rounded-lg border p-6 text-center text-xs text-muted-foreground">
						{t("You haven't finished any game yet.")}
					</p>
				) : (
					<>
						<p className="text-xs tabular-nums">
							{t("Games: {games} · Wins: {wins} ({percent}%)", {
								games: total,
								wins: wins,
								percent: winRate(total, wins),
							})}
							{hasFilter(filter) && ` · ${t("With the filter: {n}", { n: visibleItems.length })}`}
							{hasFilter(filter) && remaining && ` · ${t("more not loaded yet")}`}
						</p>
						<ScrollArea className="rounded-lg border" viewportClassName="max-h-[26rem]">
							<div className="flex flex-col divide-y">
								{visibleItems.map((f) => (
									<HistoryRow
										key={f.id}
										row={f}
										date={formatDate(f.finished)}
										onRemove={() => setToDelete(f.id)}
										onWatchReplay={(id) => void viewHistoryReplay(id).then((ok) => ok && onClose())}
									/>
								))}
								{visibleItems.length === 0 && (
									<div className="flex flex-col items-center gap-2.5 p-6 text-xs text-muted-foreground">
										<p className="text-center">
											{remaining
												? t("None of the loaded games match the filter.")
												: t("No game matches the filter.")}
										</p>
										<Button size="sm" variant="outline" onClick={() => setFilter(EMPTY_FILTER)}>
											<Icon icon="lucide:filter-x" className="size-4" />
											{t("Clear filters")}
										</Button>
									</div>
								)}
							</div>
						</ScrollArea>
						{remaining && (
							<Button
								size="sm"
								variant="outline"
								className="self-center"
								disabled={loading}
								onClick={() => void load(rows.length)}
							>
								{t("Load more ({n})", { n: total - rows.length })}
							</Button>
						)}
					</>
				)}
				<ConfirmDialog
					isOpen={toDelete !== null}
					onClose={() => setToDelete(null)}
					title={t("Delete this game from the history?")}
					description={t("Its replay is deleted too.")}
					action={t("Delete")}
					destructive
					onConfirm={async () => {
						if (toDelete === null) return;
						try {
							await call("game_delete", { id: toDelete });
							await load(0);
						} catch (e) {
							toast.error(errorMessage(e));
						}
					}}
				/>
			</AdaptiveDialog>
		</Dialog>
	);
}

function HistoryRow({
	row,
	date: formatDate,
	onRemove: onDelete,
	onWatchReplay: onViewReplay,
}: {
	row: GameRow;
	date: string;
	onRemove: () => void;
	onWatchReplay: (id: string) => void;
}) {
	const { t } = useLang();
	const how = WIN_METHODS.find((c) => c.value === row.how)?.name;
	const seats = row.players.slice(0, MAX_ROW_SEATS);
	const rest = row.players.length - seats.length;
	return (
		<div className="flex items-start gap-2 p-2 text-xs">
			<span
				className={cn(
					"flex w-20 shrink-0 items-center gap-1 pt-0.5 font-medium",
					row.won ? "text-primary" : "text-muted-foreground",
				)}
			>
				{row.won && <Icon icon="game-icons:trophy-cup" className="size-3.5" />}
				{row.won ? t("Win") : row.placing === 0 ? "—" : t("Place {place}", { place: row.placing })}
			</span>
			<span className="flex min-w-0 flex-1 flex-col gap-0.5">
				{seats.map((j) => (
					<HistorySeat key={j.player} j={j} solo={row.players.length === 1} />
				))}
				{rest > 0 && (
					<span className="text-[11px] text-muted-foreground">
						{t("and {n} more", { n: rest })}
					</span>
				)}
				<span className="truncate text-[11px] text-muted-foreground">
					{[
						formatDate,
						how ? t(how) : null,
						t("Rounds: {rounds} · Duration: {duration}", {
							rounds: row.rounds,
							duration: formatDuration(row.durationMs),
						}),
					]
						.filter(Boolean)
						.join(" · ")}
				</span>
			</span>
			{row.replayable && (
				<Button size="xs" variant="outline" onClick={() => onViewReplay(row.id)}>
					{t("Watch replay")}
				</Button>
			)}
			<WithTooltip content={t("Delete")}>
				<Button size="icon-sm" variant="ghost" onClick={onDelete} aria-label={t("Delete")}>
					<Icon icon="lucide:trash-2" className="size-3.5" />
				</Button>
			</WithTooltip>
		</div>
	);
}

/** A seat: who, with which deck and with which list (if it was not the whole deck). */
function HistorySeat({ j, solo }: { j: HistoryPlayer; solo: boolean }) {
	const { t } = useLang();
	const deckName = useDeckName();
	return (
		<span className="flex min-w-0 items-center gap-1.5">
			<span className="size-2 shrink-0 rounded-full" style={{ background: j.color }} />
			{!solo && <span className="shrink-0 font-medium">{j.name}</span>}
			<span className="truncate">{j.deck ? deckName(j.deck) : t("Another player's deck")}</span>
			{j.listName !== "" && (
				<span className="shrink-0 rounded bg-muted px-1 text-[10px] text-muted-foreground">
					{t("List: {list} · {n} cards", { list: j.listName, n: j.listCards })}
				</span>
			)}
			{j.listName === "" && j.listId !== "" && (
				<span className="shrink-0 rounded bg-muted px-1 text-[10px] text-muted-foreground">
					{t("List deleted")}
				</span>
			)}
			{!solo && j.placing > 0 && (
				<span className="ml-auto shrink-0 text-[10px] text-muted-foreground tabular-nums">
					{t("Place {place}", { place: j.placing })}
				</span>
			)}
		</span>
	);
}
