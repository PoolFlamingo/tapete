import { useEffect, useMemo, useRef, useState } from "react";
import { toast } from "sonner";
import type { Collection } from "@/bindings/Collection";
import type { DeckCard } from "@/bindings/DeckCard";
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
import { Progress } from "@/components/ui/progress";
import { ToggleGroup, ToggleGroupItem } from "@/components/ui/toggle-group";
import { call } from "@/lib/ipc";
import { runJob } from "@/lib/jobs";
import { useCloseGuardState } from "@/lib/open-dialogs";
import { useDeck } from "@/stores/deck-store";
import { useUi } from "@/stores/ui-store";
import { ownDataOf, scryfallIdOf, usedNumbers } from "./groups";
import { rememberCollection, rememberedCollection } from "./use-draft";

/**
 * **Design the deck**: a draft for each Scryfall (or linked custom) card that has no design yet,
 * with the chosen collection and the Scryfall art as a placeholder. Rust makes them in order and
 * numbers them; when done they enter the deck in one go (a single “undo” removes them).
 */
export function BatchDialog() {
	const isOpen = useUi((s) => s.dialog?.kind === "designDeck");
	return (
		<Dialog open={isOpen} onOpenChange={(o) => !o && useUi.getState().open(null)}>
			{isOpen && <Content />}
		</Dialog>
	);
}

const withoutDesign = (c: DeckCard) =>
	!c.design && (scryfallIdOf(c) !== null || ownDataOf(c) !== null);

function Content() {
	const { t, message } = useLang();
	const cards = useDeck((s) => s.deck?.cards ?? []);
	const lang = useDeck((s) => s.deck?.settings.designLang ?? "es");
	const selection = useUi((s) => s.selection);
	const [scope, setScope] = useState<"all" | "selection">(
		selection.length > 1 ? "selection" : "all",
	);
	const [collections, setCollections] = useState<Collection[]>([]);
	const [collection, setCollection] = useState<string>(rememberedCollection() ?? "");
	const [progress, setProgress] = useState<{ doneCount: number; total: number } | null>(null);
	const jobId = useRef<number | null>(null);

	useEffect(() => {
		call("collection_list", {})
			.then(setCollections)
			.catch(() => {});
	}, []);

	const chosenCards = useMemo(() => {
		const sel = new Set(selection);
		return cards.filter((c) => withoutDesign(c) && (scope === "all" || sel.has(c.id)));
	}, [cards, selection, scope]);

	const begin = async () => {
		const deck = useDeck.getState().deck;
		if (!deck || chosenCards.length === 0) return;
		const completed: DeckCard[] = [];
		let failed = 0;
		const col = collection || null;
		rememberCollection(col);
		setProgress({ doneCount: 0, total: chosenCards.length });
		try {
			const { jobId: id, fin: end } = await runJob(
				"design://progress",
				"design://done",
				() =>
					call("design_drafts_for_deck", {
						cards: chosenCards,
						used: usedNumbers(deck.cards),
						collection: col,
						lang,
					}),
				(p) => {
					setProgress({ doneCount: p.done, total: p.total });
					if (p.card) completed.push(p.card);
					if (p.failed) failed++;
				},
			);
			jobId.current = id;
			const final = await end;
			jobId.current = null;
			// What was done goes in all at once, also if it was cancelled halfway.
			if (completed.length > 0) {
				const byId = new Map(completed.map((c) => [c.id, c]));
				useDeck.getState().setCards((cs) => cs.map((c) => byId.get(c.id) ?? c));
			}
			if (final.error && final.error.code !== "Cancelled") toast.error(message(final.error));
			useUi.getState().announce(t("{n} drafts made", { n: completed.length }));
			if (failed > 0) toast.warning(t("{n} cards couldn't be prepared.", { n: failed }));
			// It only closes if this dialog is still open.
			if (useUi.getState().dialog?.kind === "designDeck") useUi.getState().open(null);
		} catch (e) {
			toast.error(message(e));
			setProgress(null);
		}
	};

	const cancel = () => {
		if (jobId.current !== null) void call("job_cancel", { jobId: jobId.current });
	};

	const running = progress !== null;
	useCloseGuardState({ inProgress: running, unsaved: false });
	const none = "__none";
	return (
		<AdaptiveDialog className="sm:max-w-md" busy={running} onInterrupt={cancel}>
			<DialogHeader>
				<DialogTitle>{t("Design the deck")}</DialogTitle>
				<DialogDescription className="text-xs">
					{t(
						"A draft for every card without a design: the real card's texts, Scryfall's art for now and its number in deck order. Then you review them one by one.",
					)}
				</DialogDescription>
			</DialogHeader>
			<div className="flex flex-col gap-2.5">
				{selection.length > 1 && (
					<ToggleGroup
						type="single"
						size="sm"
						value={scope}
						onValueChange={(v) => (v === "all" || v === "selection") && setScope(v)}
						disabled={running}
					>
						<ToggleGroupItem value="all" className="px-3 text-xs">
							{t("The whole deck")}
						</ToggleGroupItem>
						<ToggleGroupItem value="selection" className="px-3 text-xs">
							{t("Only the selected ones")}
						</ToggleGroupItem>
					</ToggleGroup>
				)}
				<Row label={t("Collection")}>
					<SelectField
						value={collection || none}
						options={[
							{ value: none, label: t("None##feminine") },
							...collections.map((c) => ({ value: c.id, label: c.name })),
						]}
						onChange={(v) => setCollection(v === none ? "" : v)}
						width="w-48"
					/>
				</Row>
				<p className="text-xs text-muted-foreground">
					{chosenCards.length === 0
						? t("There are no cards without a design that can be designed.")
						: t("{n} cards without a design", { n: chosenCards.length })}
				</p>
				{progress && (
					<div className="flex flex-col gap-1.5">
						<Progress value={(progress.doneCount * 100) / Math.max(1, progress.total)} />
						<span className="text-[11px] text-muted-foreground">
							{t("{done} of {total}", { done: progress.doneCount, total: progress.total })}
						</span>
					</div>
				)}
			</div>
			<DialogFooter>
				{running ? (
					<Button size="sm" variant="outline" onClick={cancel}>
						{t("Cancel")}
					</Button>
				) : (
					<Button size="sm" onClick={begin} disabled={chosenCards.length === 0}>
						{running ? (
							<Icon icon="lucide:loader-2" className="animate-spin" />
						) : (
							<Icon icon="lucide:wand-2" />
						)}
						{t("Make the drafts")}
					</Button>
				)}
			</DialogFooter>
		</AdaptiveDialog>
	);
}
