import { useEffect, useState } from "react";
import { toast } from "sonner";
import type { CardSummary } from "@/bindings/CardSummary";
import type { DeckCard } from "@/bindings/DeckCard";
import { AdaptiveDialog } from "@/components/adaptive-dialog";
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
import { scryfallIdOf } from "@/features/design/groups";
import { cardById } from "@/features/preview/card-actions";
import { ScrollRootContext } from "@/features/preview/visibility";
import { searchUrl } from "@/lib/image-url";
import { call } from "@/lib/ipc";
import { useDeck } from "@/stores/deck-store";
import { useUi } from "@/stores/ui-store";
import { CardGrid } from "./card-grid";
import { fetchCard } from "./fetch-card";
import { languageForRust, SearchFilters } from "./filters";

/**
 * “Change variant”: all the printings of the card (language and high resolution filters), a large
 * view of the chosen one, and replace only this copy or all with the same name.
 */
export function VariantDialog() {
	const dialog = useUi((s) => s.dialog);
	const id = dialog?.kind === "variant" ? dialog.id : null;
	const card = id ? cardById(id) : undefined;
	return (
		<Dialog open={!!card} onOpenChange={(o) => !o && useUi.getState().open(null)}>
			{card && <Content card={card} />}
		</Dialog>
	);
}

/** The new card keeps what belongs to the copy: id, pinned state, adjustments and a chosen back. */
function replaceCard(previous: DeckCard, created: DeckCard): DeckCard {
	return {
		...created,
		id: previous.id,
		locked: previous.locked,
		edits: previous.edits,
		back: previous.back.kind === "custom" ? previous.back : created.back,
	};
}

/**
 * The copies “all” reaches. A card, by its name; a token, by its printing: a deck may have several
 * different ones called the same (a 1/1 Spirit with flying and a 4/5 one).
 */
export function isSameCard(a: DeckCard, b: DeckCard): boolean {
	if (a.meta.name !== b.meta.name) return false;
	return b.source.kind !== "token" || scryfallIdOf(a) === scryfallIdOf(b);
}

function Content({ card }: { card: DeckCard }) {
	const { t, message } = useLang();
	const [lang, setLang] = useState(card.meta.lang ?? "any");
	const [highRes, setHighRes] = useState(false);
	const [list, setList] = useState<CardSummary[] | null>(null);
	const [chosen, setChosen] = useState<CardSummary | null>(null);
	const [loading, setLoading] = useState(false);
	const [applying, setApplying] = useState(false);
	const [viewport, setViewport] = useState<HTMLDivElement | null>(null);
	const name = card.meta.name;
	const scryfallId = scryfallIdOf(card);
	const copies = useDeck((s) => s.deck?.cards.filter((c) => isSameCard(c, card)).length ?? 0);

	useEffect(() => {
		let isCurrent = true;
		setLoading(true);
		call("card_prints", {
			name: name,
			lang: languageForRust(lang),
			highresOnly: highRes,
			like: scryfallId,
		})
			.then((r) => isCurrent && setList(r))
			.catch((e) => {
				if (!isCurrent) return;
				// Without network it is not known whether there are any: “no printings” would be a lie.
				setList(null);
				toast.error(message(e));
			})
			.finally(() => isCurrent && setLoading(false));
		return () => {
			isCurrent = false;
		};
	}, [name, scryfallId, lang, highRes, message]);

	const apply = async (all: boolean) => {
		if (!chosen) return;
		setApplying(true);
		try {
			const created = await fetchCard(chosen);
			useDeck
				.getState()
				.setCards((cs) =>
					cs.map((c) =>
						c.id === card.id || (all && isSameCard(c, card)) ? replaceCard(c, created) : c,
					),
				);
			useUi
				.getState()
				.announce(
					all
						? t("Printing changed on every copy of {card}", { card: name })
						: t("Printing changed"),
				);
			useUi.getState().open(null);
		} catch (e) {
			toast.error(message(e));
		} finally {
			setApplying(false);
		}
	};

	return (
		<AdaptiveDialog className="flex max-h-[88vh] flex-col sm:max-w-5xl" busy={applying}>
			<DialogHeader>
				<DialogTitle>{t("Change printing of {card}", { card: name })}</DialogTitle>
				<DialogDescription>
					{card.meta.set
						? t("Current: {set} {num}", {
								set: card.meta.set.toUpperCase(),
								num: card.meta.collectorNumber ?? "",
							})
						: ""}
				</DialogDescription>
			</DialogHeader>
			<div data-filter="">
				<SearchFilters lang={lang} onLang={setLang} altaRes={highRes} onAltaRes={setHighRes} />
			</div>
			<div className="flex min-h-0 flex-1 gap-4">
				<DialogBody className="min-h-72 flex-1" onViewportChange={setViewport}>
					<ScrollRootContext.Provider value={viewport}>
						{loading && !list ? (
							<div className="flex justify-center py-16">
								<Icon
									icon="lucide:loader-2"
									className="size-5 animate-spin text-muted-foreground"
								/>
							</div>
						) : list && list.length === 0 ? (
							<p className="py-16 text-center text-xs text-muted-foreground">
								{t("No printings match those filters.")}
							</p>
						) : (
							<CardGrid
								cards={list ?? []}
								chosen={new Set(chosen ? [chosen.id] : [])}
								onPick={(c) => setChosen(c)}
								onDouble={(c) => {
									setChosen(c);
								}}
							/>
						)}
					</ScrollRootContext.Provider>
				</DialogBody>
				<div className="hidden w-64 shrink-0 flex-col gap-2 md:flex">
					<div className="aspect-[63/88] w-full overflow-hidden rounded-card bg-muted">
						{chosen?.thumb && (
							<img src={searchUrl(chosen.thumb)} alt="" className="size-full object-cover" />
						)}
					</div>
					{chosen && (
						<div className="text-xs">
							<div className="font-medium">{chosen.printedName ?? chosen.name}</div>
							<div className="text-muted-foreground">
								{chosen.setName} · {chosen.set.toUpperCase()} {chosen.collectorNumber} ·{" "}
								{chosen.lang}
							</div>
						</div>
					)}
				</div>
			</div>
			<DialogFooter>
				{/* With a single copy, “all” and “only this one” are the same. */}
				{copies > 1 && (
					<Button
						size="sm"
						variant="outline"
						onClick={() => apply(true)}
						disabled={!chosen || applying}
					>
						<Icon icon="lucide:replace-all" />
						{t("Replace all {n} copies", { n: copies })}
					</Button>
				)}
				<Button size="sm" onClick={() => apply(false)} disabled={!chosen || applying}>
					{applying ? (
						<Icon icon="lucide:loader-2" className="animate-spin" />
					) : (
						<Icon icon="lucide:replace" />
					)}
					{t("Replace only this one")}
				</Button>
			</DialogFooter>
		</AdaptiveDialog>
	);
}
