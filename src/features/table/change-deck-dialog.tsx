import { useEffect, useMemo, useState } from "react";
import type { DeckGameLists } from "@/bindings/DeckGameLists";
import type { PlayerId } from "@/bindings/PlayerId";
import { AdaptiveDialog } from "@/components/adaptive-dialog";
import { Row, SelectField } from "@/components/fields";
import { Icon } from "@/components/icon";
import { useLang } from "@/components/language-provider";
import { Button } from "@/components/ui/button";
import {
	Dialog,
	DialogDescription,
	DialogFooter,
	DialogHeader,
	DialogTitle,
} from "@/components/ui/dialog";
import { useLibrary } from "@/features/library/store";
import { call } from "@/lib/ipc";
import { useDeckName } from "@/lib/use-deck-name";
import { cn } from "@/lib/utils";
import { useNet } from "@/stores/net-store";
import { useTable } from "@/stores/table-store";
import { withProgress } from "./connection";
import { requiresList } from "./matches";

/** The list selector's value for the whole deck (Radix does not accept ""). */
const WHOLE_DECK = "*";
const NO_DECKS: never[] = [];

/**
 * **Changing deck between two games** (Pablo, 2026-12-09), if the game was created
 * allowing it. There is no sideboard: whoever wants to adjust something plays the next
 * game with another deck or another of its game lists. Rust prepares it like on starting
 * (`table_change_deck`) and tells everyone. In a local game each seat's is changed; over
 * the network, only one's own (the guest sends it to the host, who starts the next game).
 */
export function ChangeDeckDialog({ onClose }: { onClose: () => void }) {
	const { t } = useLang();
	const deckName = useDeckName();
	const everyone = useTable((s) => s.seats);
	const me = useTable((s) => s.me);
	const players = useTable((s) => s.players);
	const format = useTable((s) => s.format);
	const netRole = useNet((s) => s.role);
	const decks = useLibrary((s) => s.decks) ?? NO_DECKS;
	// Over the network, each one only changes their own deck.
	const seats = useMemo(
		() => (netRole !== null && me !== null ? [me] : everyone),
		[netRole, me, everyone],
	);
	const [seat, setSeat] = useState<PlayerId>(seats[0] ?? 0);
	const [deckId, setDeckId] = useState<string | null>(null);
	const [lists, setLists] = useState<DeckGameLists | null>(null);
	const [list, setList] = useState<string | null>(null);
	const [busy, setBusy] = useState(false);

	useEffect(() => {
		void useLibrary
			.getState()
			.load()
			.catch(() => {});
	}, []);

	useEffect(() => {
		setLists(null);
		setList(null);
		if (!deckId) return;
		let alive = true;
		call("table_lists", { deck: deckId })
			.then((l) => {
				if (!alive) return;
				setLists(l);
				setList(l.lists[0]?.id ?? null);
			})
			.catch(() => alive && setLists(null));
		return () => {
			alive = false;
		};
	}, [deckId]);

	const asksForList = requiresList(format, lists?.counted ?? 0);
	const withoutList = asksForList && !list;
	const ready = deckId !== null && lists !== null && !withoutList;

	const change = async () => {
		if (!deckId) return;
		setBusy(true);
		const ok = await withProgress(
			() => call("table_change_deck", { player: seat, deckId, list }),
			async () => true,
		);
		setBusy(false);
		if (ok) onClose();
	};

	return (
		<Dialog open onOpenChange={(o) => !o && !busy && onClose()}>
			<AdaptiveDialog className="sm:max-w-md" compact unsavedChanges={false}>
				<DialogHeader>
					<DialogTitle className="flex items-center gap-1.5">
						<Icon icon="game-icons:card-exchange" className="size-4 text-primary" />
						{t("Change deck")}
					</DialogTitle>
					<DialogDescription>
						{t("The next game is played with the deck and list you choose. The others are told.")}
					</DialogDescription>
				</DialogHeader>
				{seats.length > 1 && (
					<div className="flex flex-wrap gap-1.5">
						{seats.map((id) => (
							<button
								key={id}
								type="button"
								onClick={() => setSeat(id)}
								className={cn(
									"rounded-full border px-2.5 py-1 text-xs",
									id === seat && "border-primary bg-primary/10",
								)}
							>
								{players[id]?.name ?? "?"}
							</button>
						))}
					</div>
				)}
				<div className="flex flex-col gap-1.5">
					<Row label={t("Deck")}>
						<SelectField<string>
							value={deckId ?? ""}
							onChange={setDeckId}
							options={decks.map((d) => ({ value: d.id, label: deckName(d.name) }))}
							width="w-48"
						/>
					</Row>
					{deckId && lists && (
						<Row label={t("Game list")}>
							{asksForList && lists.lists.length === 0 ? (
								<span className="text-xs text-muted-foreground">{t("None yet")}</span>
							) : (
								<SelectField<string>
									value={list ?? WHOLE_DECK}
									onChange={(v) => setList(v === WHOLE_DECK ? null : v)}
									options={[
										...(asksForList
											? []
											: [
													{ value: WHOLE_DECK, label: t("Whole deck ({n})", { n: lists.counted }) },
												]),
										...lists.lists.map((x) => ({ value: x.id, label: x.name })),
									]}
									width="w-48"
								/>
							)}
						</Row>
					)}
					{withoutList && lists && (
						<p className="flex items-start gap-1.5 rounded-md bg-amber-500/10 p-1.5 text-[11px] text-amber-600 dark:text-amber-300">
							<Icon icon="lucide:list-checks" className="mt-0.5 size-3.5 shrink-0" />
							{t(
								"This deck has {n} cards and Commander is played with 100: make a list with the commander and 99 more.",
								{ n: lists.counted },
							)}
						</p>
					)}
				</div>
				<DialogFooter>
					<Button variant="outline" disabled={busy} onClick={onClose}>
						{t("Cancel")}
					</Button>
					<Button disabled={!ready || busy} onClick={() => void change()}>
						<Icon icon="lucide:check" className="size-4" />
						{t("Change deck")}
					</Button>
				</DialogFooter>
			</AdaptiveDialog>
		</Dialog>
	);
}
