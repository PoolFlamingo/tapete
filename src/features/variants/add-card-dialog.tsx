import { useState } from "react";
import { toast } from "sonner";
import type { CardSummary } from "@/bindings/CardSummary";
import { AdaptiveDialog } from "@/components/adaptive-dialog";
import { NumberField } from "@/components/fields";
import { Icon } from "@/components/icon";
import { useLang } from "@/components/language-provider";
import { Button } from "@/components/ui/button";
import {
	Dialog,
	DialogBody,
	DialogDescription,
	DialogFooter,
	DialogHeader,
	DialogTitle,
} from "@/components/ui/dialog";
import { Input } from "@/components/ui/input";
import { scryfallIdOf } from "@/features/design/groups";
import { cardById } from "@/features/preview/card-actions";
import { ScrollRootContext } from "@/features/preview/visibility";
import { RecognizeButton } from "@/features/recognize/recognize-button";
import { insertCards, newId, removeEntries } from "@/lib/deck-ops";
import { useFormFactor } from "@/lib/form-factor";
import { call } from "@/lib/ipc";
import { useDeck } from "@/stores/deck-store";
import { useExperimental } from "@/stores/experimental-store";
import { useUi } from "@/stores/ui-store";
import { CardGrid } from "./card-grid";
import { fetchCard } from "./fetch-card";
import { languageForRust, SearchFilters } from "./filters";
import { useSuggestions } from "./suggestions";

/**
 * “Add card”: search Scryfall (with its syntax or by name, with autocomplete), choose printing and
 * quantity, and add it at the end or in the slot it was opened from. With `change` (the id of a
 * card in the deck) it is “Change card”: the chosen one replaces that copy or all those of the same
 * card, and no quantity is chosen.
 */
export function AddCardDialog() {
	const dialog = useUi((s) => s.dialog);
	const isOpen = dialog?.kind === "add";
	const en = dialog?.kind === "add" ? dialog.at : undefined;
	const blankSlot = dialog?.kind === "add" ? dialog.slot : undefined;
	const change = dialog?.kind === "add" ? dialog.change : undefined;
	return (
		<Dialog open={isOpen} onOpenChange={(o) => !o && useUi.getState().open(null)}>
			{isOpen && <Content at={en} slot={blankSlot} change={change} />}
		</Dialog>
	);
}

function Content({
	at: en,
	slot: blankSlot,
	change,
}: {
	at?: number;
	slot?: string;
	change?: string;
}) {
	const { t, message } = useLang();
	const experimental = useExperimental();
	const { touch: isTouch } = useFormFactor();
	const previous = change ? cardById(change) : undefined;
	const previousScryfallId = previous ? scryfallIdOf(previous) : null;
	// The copies of the same card (including this one), for “change all”.
	const copies = useDeck((s) =>
		previousScryfallId
			? (s.deck?.cards.filter((c) => scryfallIdOf(c) === previousScryfallId).length ?? 0)
			: 0,
	);
	const deckLanguage = useUi((s) => s.lang);
	const [q, setQ] = useState("");
	const [suggestions, setSuggestions] = useSuggestions(q);
	const [lang, setLang] = useState(deckLanguage === "en" ? "any" : deckLanguage);
	const [highRes, setHighRes] = useState(false);
	const [results, setResults] = useState<CardSummary[] | null>(null);
	const [chosen, setChosen] = useState<CardSummary | null>(null);
	const [quantity, setQuantity] = useState(1);
	const [searching, setSearching] = useState(false);
	const [adding, setAdding] = useState(false);
	const [viewport, setViewport] = useState<HTMLDivElement | null>(null);

	const search = async (text: string, exact = false) => {
		const query = exact ? `!"${text.replace(/"/g, "")}"` : text.trim();
		if (!query) return;
		setSuggestions([]);
		setSearching(true);
		setChosen(null);
		try {
			const r = exact
				? await call("card_prints", {
						name: text,
						lang: languageForRust(lang),
						highresOnly: highRes,
						like: null,
					})
				: await call("card_search", {
						q: query,
						lang: languageForRust(lang),
						highresOnly: highRes,
					});
			setResults(r);
			if (r.length === 1) setChosen(r[0]);
		} catch (e) {
			const none = (e as { code?: string }).code === "NotFound";
			setResults(none ? [] : null);
			if (!none) toast.error(message(e));
		} finally {
			setSearching(false);
		}
	};

	const add = async (c: CardSummary | null = chosen) => {
		if (!c) return;
		setAdding(true);
		try {
			const base = await fetchCard(c);
			const freshCards = Array.from({ length: Math.max(1, quantity) }, (_, i) =>
				i === 0 ? base : { ...base, id: newId() },
			);
			// A blank slot is replaced: the card takes its position.
			useDeck
				.getState()
				.setCards((cs) =>
					insertCards(blankSlot ? removeEntries(cs, [blankSlot]) : cs, freshCards, en),
				);
			useUi
				.getState()
				.announce(t("{n} × {card} added", { n: freshCards.length, card: base.meta.name }));
			useUi.getState().open(null);
		} catch (e) {
			toast.error(message(e));
		} finally {
			setAdding(false);
		}
	};

	/**
	 * Changes the deck's card to `c`: the copy (`all`: also the others of the same card) keeps its
	 * place, pinned state, mark and own back; the rest (adjustments, design) belonged to the previous
	 * card.
	 */
	const substitute = async (all: boolean, c: CardSummary | null = chosen) => {
		if (!c || !previous) return;
		setAdding(true);
		try {
			const base = await fetchCard(c);
			useDeck.getState().setCards((cs) =>
				cs.map((x) =>
					x.id === previous.id ||
					(all && previousScryfallId && scryfallIdOf(x) === previousScryfallId)
						? {
								...base,
								id: x.id,
								locked: x.locked,
								mark: x.mark,
								back: x.back.kind === "custom" ? x.back : base.back,
							}
						: x,
				),
			);
			useUi.getState().announce(t("Changed to {card}", { card: base.meta.name }));
			useUi.getState().open(null);
		} catch (e) {
			toast.error(message(e));
		} finally {
			setAdding(false);
		}
	};

	return (
		<AdaptiveDialog className="flex max-h-[85vh] flex-col sm:max-w-4xl" busy={adding}>
			<DialogHeader>
				<DialogTitle>{previous ? t("Change card") : t("Add card")}</DialogTitle>
				<DialogDescription>
					{previous
						? t(
								"Search for the card that replaces this one. Double-click to change only this copy.",
							)
						: isTouch
							? t(
									"Search by name or with Scryfall syntax (t:dragon c:r). Tap the cards you want and press “Add”.",
								)
							: t("Search by name or with Scryfall syntax (t:dragon c:r). Double-click to add.")}
				</DialogDescription>
			</DialogHeader>
			<div className="flex flex-col gap-2.5" data-filter="">
				<div className="relative flex gap-1.5">
					<div className="relative flex-1">
						<Icon
							icon="lucide:search"
							className="pointer-events-none absolute top-2 left-2 size-4 text-muted-foreground"
						/>
						<Input
							autoFocus
							value={q}
							onChange={(e) => setQ(e.target.value)}
							onKeyDown={(e) => e.key === "Enter" && void search(q)}
							placeholder={t("Card name…")}
							className="h-8 pl-8 text-xs"
						/>
						{suggestions.length > 0 && (
							<div className="absolute inset-x-0 top-9 z-10 flex flex-col rounded-md border bg-popover p-1 shadow-lg">
								{suggestions.map((s) => (
									<button
										key={s}
										type="button"
										className="rounded-sm px-2 py-1 text-left text-xs hover:bg-accent"
										onClick={() => {
											setQ(s);
											void search(s, true);
										}}
									>
										{s}
									</button>
								))}
							</div>
						)}
					</div>
					<Button size="sm" onClick={() => search(q)} disabled={searching || !q.trim()}>
						{searching ? (
							<Icon icon="lucide:loader-2" className="animate-spin" />
						) : (
							<Icon icon="lucide:search" />
						)}
						{t("Search")}
					</Button>
					{!previous && (
						<RecognizeButton
							mode={{ kind: "deck", at: en, slot: blankSlot }}
							before={() => useUi.getState().open(null)}
						/>
					)}
				</div>
				<SearchFilters lang={lang} onLang={setLang} altaRes={highRes} onAltaRes={setHighRes} />
			</div>
			<DialogBody className="min-h-64" onViewportChange={setViewport}>
				<ScrollRootContext.Provider value={viewport}>
					{results === null ? (
						<p className="py-16 text-center text-xs text-muted-foreground">
							{t("Type a name and press Enter.")}
						</p>
					) : results.length === 0 ? (
						<p className="py-16 text-center text-xs text-muted-foreground">{t("No results.")}</p>
					) : (
						<CardGrid
							cards={results}
							chosen={new Set(chosen ? [chosen.id] : [])}
							onPick={(c) => setChosen(c)}
							onDouble={(c) => {
								setChosen(c);
								void (previous ? substitute(false, c) : add(c));
							}}
						/>
					)}
				</ScrollRootContext.Provider>
			</DialogBody>
			<DialogFooter className="items-center">
				{experimental && !previous && !chosen && (
					<Button
						size="sm"
						variant="outline"
						onClick={() => useUi.getState().open({ kind: "ownCard", at: en, slot: blankSlot })}
					>
						<Icon icon="game-icons:erlenmeyer" />
						{t("Create an experimental card…")}
					</Button>
				)}
				<span className="mr-auto truncate text-xs text-muted-foreground">
					{chosen
						? `${chosen.printedName ?? chosen.name} · ${chosen.set.toUpperCase()} ${chosen.collectorNumber}`
						: results
							? t("{n} results", { n: results.length })
							: ""}
				</span>
				{previous ? (
					<>
						{copies > 1 && (
							<Button
								size="sm"
								variant="outline"
								onClick={() => substitute(true)}
								disabled={!chosen || adding}
							>
								{t("Change all copies")}
							</Button>
						)}
						<Button size="sm" onClick={() => substitute(false)} disabled={!chosen || adding}>
							{adding ? (
								<Icon icon="lucide:loader-2" className="animate-spin" />
							) : (
								<Icon icon="lucide:repeat-2" />
							)}
							{t("Change")}
						</Button>
					</>
				) : (
					<>
						{/* On mobile the footer is stacked: “Copies” and its field, in one row. */}
						<div className="flex items-center justify-between gap-2 sm:contents">
							<span className="text-xs">{t("Copies")}</span>
							<NumberField
								value={quantity}
								onChange={(v) => setQuantity(Math.max(1, Math.round(v ?? 1)))}
								min={1}
								max={99}
								step={1}
								width="w-16"
							/>
						</div>
						<Button size="sm" onClick={() => add()} disabled={!chosen || adding}>
							{adding ? (
								<Icon icon="lucide:loader-2" className="animate-spin" />
							) : (
								<Icon icon="lucide:plus" />
							)}
							{t("Add")}
						</Button>
					</>
				)}
			</DialogFooter>
		</AdaptiveDialog>
	);
}
