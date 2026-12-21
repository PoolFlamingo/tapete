import { useEffect, useState } from "react";
import { toast } from "sonner";
import type { DeckGameLists } from "@/bindings/DeckGameLists";
import type { Format } from "@/bindings/Format";
import type { ListPrices } from "@/bindings/ListPrices";
import { AdaptiveDialog } from "@/components/adaptive-dialog";
import { Icon } from "@/components/icon";
import { useLang } from "@/components/language-provider";
import { Button } from "@/components/ui/button";
import { Dialog, DialogDescription, DialogHeader, DialogTitle } from "@/components/ui/dialog";
import { WithTooltip } from "@/components/ui/with-tooltip";
import { useLibrary } from "@/features/library/store";
import { call } from "@/lib/ipc";
import { useDeckName } from "@/lib/use-deck-name";
import { useUi } from "@/stores/ui-store";
import { playedCount } from "../unidentified";
import { GameListDialog } from "./game-list-dialog";
import { ListPricesDialog, useListTotal } from "./list-prices-dialog";
import { formatOf, useGameLists } from "./store";
import { useListPrices } from "./use-list-prices";

/**
 * A deck's game lists, each one opening the editor, and “New game list…”. The same rows in the
 * “Game lists” section of Deck and in the dialog of a deck's menu. `refreshKey`: something that
 * changes when the deck was saved again (its counted cards may have changed).
 */
export function GameListRows({ deckId, refreshKey }: { deckId: string; refreshKey?: number }) {
	const { t, message: errorMessage } = useLang();
	const version = useGameLists((s) => s.version);
	const [lists, setLists] = useState<DeckGameLists | null>(null);
	const [format, setFormat] = useState<Format | null>(null);
	const [opening, setOpening] = useState(false);
	// The list whose price breakdown is open.
	const [breakdown, setBreakdown] = useState<string | null>(null);
	const { prices, error, refresh } = useListPrices(deckId, lists?.lists ?? null);
	const unidentified = useUi((s) => s.table.unidentified);
	const shown = lists?.lists.find((l) => l.id === breakdown) ?? null;
	useEffect(() => {
		let alive = true;
		void refreshKey;
		void version;
		Promise.all([call("table_lists", { deck: deckId }), formatOf(deckId)])
			.then(([l, f]) => {
				if (!alive) return;
				setLists(l);
				setFormat(f);
			})
			.catch(() => alive && setLists(null));
		return () => {
			alive = false;
		};
	}, [deckId, version, refreshKey]);
	const edit = async (list: DeckGameLists["lists"][number] | null) => {
		setOpening(true);
		try {
			await useGameLists.getState().edit(deckId, list);
		} catch (e) {
			toast.error(errorMessage(e));
		} finally {
			setOpening(false);
		}
	};
	// Like the table's entry (`DeckRules::requires_list`): Commander with more than 100 that count.
	const needsOne =
		format === "commander" && playedCount(lists, unidentified) > 100 && !lists?.lists.length;
	return (
		<div className="flex flex-col gap-1.5">
			{lists && lists.lists.length > 0 ? (
				<ul className="flex flex-col gap-1 p-1">
					{lists.lists.map((l) => (
						<li key={l.id} className="flex items-stretch gap-1">
							<button
								type="button"
								onClick={() => void edit(l)}
								disabled={opening}
								className="flex min-h-8 min-w-0 flex-1 items-center gap-2 rounded-md border bg-card/40 px-2.5 py-1.5 text-left text-xs outline-none transition-colors hover:bg-accent focus-visible:ring-2 focus-visible:ring-ring [[data-touch]_&]:min-h-10"
							>
								{l.commanders.length > 0 ? (
									<Icon icon="game-icons:crown" className="size-3.5 shrink-0 text-amber-500" />
								) : (
									<Icon
										icon="lucide:list-checks"
										className="size-3.5 shrink-0 text-muted-foreground"
									/>
								)}
								<span className="min-w-0 flex-1 truncate font-medium">{l.name}</span>
								<span className="shrink-0 tabular-nums text-muted-foreground">
									{t("{n} cards", { n: l.commanders.length + l.cards.length })}
								</span>
								<Icon icon="lucide:pencil" className="size-3.5 shrink-0 text-muted-foreground" />
							</button>
							<ListPriceButton
								prices={prices?.get(l.id)}
								failed={error !== null}
								onClick={() => setBreakdown(l.id)}
							/>
						</li>
					))}
				</ul>
			) : (
				<p className="text-[11px] text-muted-foreground">
					{t("No game lists: the whole deck is played.")}
				</p>
			)}
			{needsOne && (
				<p className="flex items-center gap-1.5 text-[11px] text-amber-600 dark:text-amber-400">
					<Icon icon="lucide:alert-triangle" className="size-3.5 shrink-0" />
					{t("With more than 100 cards, Commander needs a game list to be played.")}
				</p>
			)}
			<Button size="sm" variant="outline" onClick={() => void edit(null)} disabled={opening}>
				{opening ? (
					<Icon icon="lucide:loader-2" className="animate-spin" />
				) : (
					<Icon icon="lucide:list-plus" />
				)}
				{t("New game list…")}
			</Button>
			<ListPricesDialog
				isOpen={shown !== null}
				onClose={() => setBreakdown(null)}
				name={shown?.name ?? ""}
				prices={(shown && prices?.get(shown.id)) || null}
				error={error}
				onRefresh={refresh}
			/>
		</div>
	);
}

/** The total price of a list; it opens the breakdown card by card. */
function ListPriceButton({
	prices,
	failed,
	onClick,
}: {
	prices: ListPrices | undefined;
	failed: boolean;
	onClick: () => void;
}) {
	const { t } = useLang();
	const total = useListTotal(prices);
	return (
		<WithTooltip content={t("Price breakdown")}>
			<button
				type="button"
				onClick={onClick}
				aria-label={total ? `${t("Price breakdown")}: ${total}` : t("Price breakdown")}
				className="flex min-h-8 shrink-0 items-center justify-center rounded-md border bg-card/40 px-2 text-xs font-medium tabular-nums outline-none transition-colors hover:bg-accent focus-visible:ring-2 focus-visible:ring-ring [[data-touch]_&]:min-h-10"
			>
				{total ??
					(failed ? (
						"—"
					) : (
						<Icon icon="lucide:loader-2" className="size-3.5 animate-spin text-muted-foreground" />
					))}
			</button>
		</WithTooltip>
	);
}

/**
 * The dialogs of the game lists opened from outside the table (`store.ts`): the list of a deck,
 * from its menu, and the editor. Mounted once in the shell.
 */
export function GameListsDialogs() {
	const { t } = useLang();
	const manager = useGameLists((s) => s.manager);
	const editing = useGameLists((s) => s.editing);
	const deckName = useDeckName();
	const saved = useLibrary((s) => s.decks?.find((d) => d.id === manager)?.name ?? "");
	const store = useGameLists.getState();
	return (
		<>
			<Dialog open={manager !== null} onOpenChange={(o) => !o && store.closeManager()}>
				<AdaptiveDialog className="sm:max-w-md" unsavedChanges={false}>
					<DialogHeader>
						<DialogTitle>{t("Game lists")}</DialogTitle>
						<DialogDescription>
							{saved ? `${deckName(saved)} · ` : ""}
							{t("Which cards of the deck you play with. The deck doesn't change.")}
						</DialogDescription>
					</DialogHeader>
					{manager && <GameListRows deckId={manager} />}
				</AdaptiveDialog>
			</Dialog>
			{editing && (
				<GameListDialog
					isOpen
					onClose={store.closeEditor}
					deckId={editing.deckId}
					format={editing.format}
					list={editing.list}
					onSaved={store.changed}
					onRemoved={store.changed}
				/>
			)}
		</>
	);
}
