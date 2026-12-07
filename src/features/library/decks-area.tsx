import { type ReactNode, useMemo, useState } from "react";
import type { DeckSummary } from "@/bindings/DeckSummary";
import { Icon } from "@/components/icon";
import { useLang } from "@/components/language-provider";
import { Button } from "@/components/ui/button";
import {
	Empty,
	EmptyContent,
	EmptyDescription,
	EmptyHeader,
	EmptyMedia,
	EmptyTitle,
} from "@/components/ui/empty";
import { ScrollArea } from "@/components/ui/scroll-area";
import { ScrollRootContext } from "@/features/preview/visibility";
import { cn } from "@/lib/utils";
import { useUi } from "@/stores/ui-store";
import { GridView } from "./grid-view";
import { ListView } from "./list-view";
import {
	filterDecks,
	type Group,
	type GroupKey,
	groupDecks,
	hasFilters,
	sortDecks,
} from "./organize";
import { ColorIdentityPips, colorsName, DECK_KINDS, LANGUAGES, TagChip, useMoney } from "./parts";
import { useAnchor, useFilters, usePrefs } from "./preferences";
import { SampleDecksDialog } from "./sample-decks-dialog";
import { useSampleDecks } from "./sample-store";
import { useLibrary } from "./store";
import { ActiveFilters } from "./toolbar";

export type Organized = {
	visibles: DeckSummary[];
	groups: Group[];
	collapsed: Set<string>;
	collapse: (id: string) => void;
	/** The ids in on-screen order (without repeats or those in collapsed groups). */
	onScreen: string[];
};

/** The library decks filtered, sorted and split into groups according to what the screen says. */
export function useOrganized(): Organized {
	const decks = useLibrary((s) => s.decks);
	const details = useLibrary((s) => s.details);
	const tags = useLibrary((s) => s.tags);
	const prefs = usePrefs();
	const { filters } = useFilters();
	const [collapsed, setCollapsed] = useState<Set<string>>(new Set());

	const visibleList = useMemo(
		() =>
			sortDecks(
				filterDecks(decks ?? [], details, tags, filters),
				details,
				prefs.sort,
				prefs.ascending,
				prefs.favoritesFirst,
			),
		[decks, details, tags, filters, prefs.sort, prefs.ascending, prefs.favoritesFirst],
	);
	const groups = useMemo(
		() => groupDecks(visibleList, details, tags, prefs.groupBy),
		[visibleList, details, tags, prefs.groupBy],
	);
	const onScreen = useMemo(
		() => [
			...new Set(
				groups.filter((g) => !collapsed.has(g.id)).flatMap((g) => g.decks.map((d) => d.id)),
			),
		],
		[groups, collapsed],
	);
	const toggleCollapsed = (id: string) =>
		setCollapsed((p) => {
			const n = new Set(p);
			if (n.has(id)) n.delete(id);
			else n.add(id);
			return n;
		});
	return {
		visibles: visibleList,
		groups: groups,
		collapsed: collapsed,
		collapse: toggleCollapsed,
		onScreen: onScreen,
	};
}

/**
 * What is below the bar: the filter chips, the decks (in groups, as a grid or a list) and the
 * footer. `floating` goes on top, at the bottom edge (the library's selection bar).
 */
export function DecksArea({ org: organized, floating }: { org: Organized; floating?: ReactNode }) {
	const { t } = useLang();
	const decks = useLibrary((s) => s.decks);
	const counting = useLibrary((s) => s.counting);
	const prefs = usePrefs();
	const { filters, clear } = useFilters();
	const anchor = useAnchor("decks");
	const [viewport, setViewport] = useState<HTMLDivElement | null>(null);
	const totalDecks = decks?.length ?? 0;
	const ViewComponent = prefs.view === "list" ? ListView : GridView;
	const isGrouped = prefs.groupBy !== "none";
	return (
		<div className="relative flex min-w-0 flex-1 flex-col" data-tutorial={anchor}>
			<ActiveFilters />
			<SampleDecksDialog />
			{floating}
			<ScrollArea className="min-h-0 flex-1" onViewportChange={setViewport}>
				<ScrollRootContext.Provider value={viewport}>
					{decks === null ? null : totalDecks === 0 ? (
						<Empty className="mt-16">
							<EmptyHeader>
								<EmptyMedia variant="icon">
									<Icon icon="lucide:layers" />
								</EmptyMedia>
								<EmptyTitle>{t("No saved decks")}</EmptyTitle>
								<EmptyDescription>
									{t(
										"Decks save themselves while you work: paste a list or add cards in the “Deck” tab.",
									)}
								</EmptyDescription>
							</EmptyHeader>
							<EmptyContent>
								<Button size="sm" onClick={() => useUi.getState().setView("deck")}>
									<Icon icon="lucide:plus" className="size-4" />
									{t("Start a deck")}
								</Button>
								<Button
									size="sm"
									variant="outline"
									onClick={() => useSampleDecks.getState().show()}
								>
									<Icon icon="lucide:library-big" className="size-4" />
									{t("Sample decks…")}
								</Button>
							</EmptyContent>
						</Empty>
					) : organized.visibles.length === 0 ? (
						<Empty className="mt-16">
							<EmptyHeader>
								<EmptyMedia variant="icon">
									<Icon icon="lucide:filter-x" />
								</EmptyMedia>
								<EmptyTitle>{t("No deck matches")}</EmptyTitle>
								<EmptyDescription>
									{counting
										? t("Deck colours and prices are still being worked out.")
										: t("Try another search or remove a filter.")}
								</EmptyDescription>
							</EmptyHeader>
							{hasFilters(filters) && (
								<EmptyContent>
									<Button size="sm" variant="outline" onClick={clear}>
										<Icon icon="lucide:x" />
										{t("Clear filters")}
									</Button>
								</EmptyContent>
							)}
						</Empty>
					) : (
						<div className="flex flex-col gap-2.5 p-2.5">
							{organized.groups.map((g) =>
								isGrouped ? (
									<section key={g.id} className="flex flex-col gap-2.5">
										<button
											type="button"
											onClick={() => organized.collapse(g.id)}
											className="flex items-center gap-2 self-start rounded-md px-1 py-0.5 text-xs font-semibold hover:bg-accent [[data-touch]_&]:min-h-11"
										>
											<Icon
												icon="lucide:chevron-right"
												className={cn(
													"size-3.5 text-muted-foreground transition-transform",
													!organized.collapsed.has(g.id) && "rotate-90",
												)}
											/>
											<GroupTitle group={g.key} counting={counting} />
											<span className="font-mono text-[10px] font-normal text-muted-foreground tabular-nums">
												{g.decks.length}
											</span>
										</button>
										{!organized.collapsed.has(g.id) && <ViewComponent decks={g.decks} />}
									</section>
								) : (
									<ViewComponent key={g.id} decks={g.decks} />
								),
							)}
						</div>
					)}
				</ScrollRootContext.Provider>
			</ScrollArea>
			<Footer visibles={organized.visibles} total={totalDecks} />
		</div>
	);
}

/** A group's title according to what it is of. */
function GroupTitle({ group: c, counting }: { group: GroupKey; counting: boolean }) {
	const { t } = useLang();
	switch (c.kind) {
		case "all":
			return <span>{t("All decks")}</span>;
		case "tag":
			return <TagChip tag={c.tag} className="text-[11px]" />;
		case "untagged":
			return <span className="text-muted-foreground">{t("Untagged")}</span>;
		case "color":
			return (
				<span className="flex items-center gap-1.5">
					<ColorIdentityPips colors={c.colors} />
					{t(colorsName(c.colors))}
				</span>
			);
		case "kind":
			return <span>{t(DECK_KINDS[c.deckKind])}</span>;
		case "language":
			return c.language ? (
				<span>{t(LANGUAGES[c.language] ?? c.language.toUpperCase())}</span>
			) : (
				<span className="text-muted-foreground">{t("No language")}</span>
			);
		case "noData":
			return (
				<span className="text-muted-foreground">{counting ? t("Calculating…") : t("No data")}</span>
			);
	}
}

/** At the bottom: how many are shown, how many cards they add up to and what they would cost. */
function Footer({ visibles: visibleList, total }: { visibles: DeckSummary[]; total: number }) {
	const { t } = useLang();
	const details = useLibrary((s) => s.details);
	const counting = useLibrary((s) => s.counting);
	const money = useMoney();
	let cards = 0;
	let eur = 0;
	let usd = 0;
	let hasEur = false;
	for (const d of visibleList) {
		cards += d.cardCount;
		const x = details[d.id];
		if (x?.priceEur != null) {
			eur += x.priceEur;
			hasEur = true;
		}
		if (x?.priceUsd != null) usd += x.priceUsd;
	}
	const price = hasEur ? money(eur, "EUR") : usd > 0 ? money(usd, "USD") : null;
	const parts: [string, ReactNode][] = [
		[
			"decks",
			visibleList.length === total
				? t("{n} decks", { n: total })
				: t("Showing {a} of {b} decks", { a: visibleList.length, b: total }),
		],
		["cards", t("{n} cards", { n: cards })],
	];
	if (price) parts.push(["price", `≈ ${price}`]);
	return (
		<footer className="flex items-center gap-2 border-t px-3 py-1 text-[10px] text-muted-foreground">
			{parts.map(([k, p], i) => (
				<span key={k} className="flex items-center gap-2">
					{i > 0 && <span aria-hidden>·</span>}
					{p}
				</span>
			))}
			{counting && (
				<span className="ml-auto animate-pulse">{t("Working out colours and prices…")}</span>
			)}
		</footer>
	);
}
