import { useEffect, useRef, useState } from "react";
import { toast } from "sonner";
import type { CardSort } from "@/bindings/CardSort";
import { SelectField, type SelectOption } from "@/components/fields";
import { Icon } from "@/components/icon";
import { useLang } from "@/components/language-provider";
import { MenuSheet } from "@/components/menu-sheet";
import { Button } from "@/components/ui/button";
import { Input } from "@/components/ui/input";
import { ScrollArea } from "@/components/ui/scroll-area";
import { WithTooltip } from "@/components/ui/with-tooltip";
import { ScrollRootContext, useVisible } from "@/features/preview/visibility";
import { RecognizeButton } from "@/features/recognize/recognize-button";
import { CardGrid } from "@/features/variants/card-grid";
import { useSuggestions } from "@/features/variants/suggestions";
import { useFormFactor } from "@/lib/form-factor";
import { useSearch } from "@/stores/search-store";
import { CardDetailsDialog } from "./card-details";
import { FiltersPanel } from "./filters-panel";
import { countFilters, filtersKey, hasCriteria } from "./query";

/** How long to wait on changing a filter before searching (several get touched in a row). */
const FILTERS_DELAY_MS = 350;
/** No selected ones at all: tapping a card opens its details. */
const NONE = new Set<string>();

/**
 * **Search**: look up any card without touching the deck. The field accepts a name (in any
 * language) or Scryfall syntax; the filters, in a side panel when there is room or in a sheet
 * otherwise. Opening a card shows its details.
 */
export function SearchScreen() {
	const { t, message } = useLang();
	const { size } = useFormFactor();
	const withSidebar = size === "escritorio";
	const filters = useSearch((s) => s.filters);
	const results = useSearch((s) => s.results);
	const total = useSearch((s) => s.total);
	const searching = useSearch((s) => s.searching);
	const hasMore = useSearch((s) => s.hayMas);
	const nextPageFailed = useSearch((s) => s.followFailure);
	const update = useSearch((s) => s.set);
	const [filtersSheet, setFiltersSheet] = useState(false);
	const [viewport, setViewport] = useState<HTMLDivElement | null>(null);
	const [showSuggestions, setShowSuggestions] = useState(false);
	const [suggestions] = useSuggestions(filters.exact ? "" : filters.text);

	const runSearch = () => {
		setShowSuggestions(false);
		useSearch
			.getState()
			.search()
			.catch((e) => toast.error(message(e)));
	};

	// Changing a filter or the order searches again on its own; coming back to the screen does not.
	const key = filtersKey(filters);
	const previousKey = useRef(key);
	const runSearchRef = useRef(runSearch);
	runSearchRef.current = runSearch;
	useEffect(() => {
		if (key === previousKey.current) return;
		previousKey.current = key;
		const id = setTimeout(() => runSearchRef.current(), FILTERS_DELAY_MS);
		return () => clearTimeout(id);
	}, [key]);

	const orders: SelectOption<CardSort>[] = [
		{ value: "name", label: t("Name") },
		{ value: "date", label: t("Release date") },
		{ value: "cost", label: t("Mana cost") },
		{ value: "rarity", label: t("Rarity") },
		{ value: "power", label: t("Power") },
		{ value: "eur", label: t("Price (€)") },
		{ value: "usd", label: t("Price ($)") },
	];
	const filterCount = countFilters(filters);

	return (
		<div className="flex h-full min-h-0">
			{withSidebar && (
				<aside className="w-64 shrink-0 border-r" data-tutorial="buscar-filtros">
					<ScrollArea className="h-full">
						<div className="p-2.5">
							<FiltersPanel />
						</div>
					</ScrollArea>
				</aside>
			)}
			<div className="flex min-w-0 flex-1 flex-col">
				<div className="flex shrink-0 items-center gap-1.5 border-b p-2.5">
					<div className="relative min-w-0 flex-1" data-tutorial="buscar-campo">
						<Icon
							icon="lucide:search"
							className="pointer-events-none absolute top-1/2 left-2 size-4 -translate-y-1/2 text-muted-foreground"
						/>
						<Input
							value={filters.text}
							onChange={(e) => {
								update({ text: e.target.value, exact: false });
								setShowSuggestions(true);
							}}
							onBlur={() => setShowSuggestions(false)}
							onKeyDown={(e) => {
								if (e.key === "Enter") runSearch();
								if (e.key === "Escape") setShowSuggestions(false);
							}}
							placeholder={t("Card name…")}
							aria-label={t("Search")}
							enterKeyHint="search"
							className="h-8 pl-8 text-xs"
						/>
						{showSuggestions && suggestions.length > 0 && (
							<div
								// So that tapping a suggestion does not first take focus away from the field and
								// close it.
								onMouseDown={(e) => e.preventDefault()}
								className="absolute inset-x-0 top-full z-20 mt-1 flex flex-col rounded-md border bg-popover p-1 shadow-lg"
							>
								{suggestions.map((s) => (
									<button
										key={s}
										type="button"
										className="min-h-8 rounded-sm px-2 py-1 text-left text-xs hover:bg-accent"
										onClick={() => {
											update({ text: s, exact: true });
											runSearch();
										}}
									>
										{s}
									</button>
								))}
							</div>
						)}
					</div>
					<Button size="sm" onClick={runSearch} disabled={searching || !hasCriteria(filters)}>
						{searching ? (
							<Icon icon="lucide:loader-2" className="animate-spin" />
						) : (
							<Icon icon="lucide:search" />
						)}
						<span className="max-sm:sr-only">{t("Search")}</span>
					</Button>
					<RecognizeButton mode={{ kind: "buscar" }} withText />
					{!withSidebar && (
						<Button
							size="sm"
							variant="outline"
							aria-label={t("Filters")}
							data-tutorial="buscar-filtros"
							onClick={() => setFiltersSheet(true)}
						>
							<Icon icon="lucide:sliders-horizontal" />
							<span className="max-sm:sr-only">{t("Filters")}</span>
							{filterCount > 0 && (
								<span className="rounded-full bg-primary px-1.5 text-[10px] leading-4 font-semibold text-primary-foreground">
									{filterCount}
								</span>
							)}
						</Button>
					)}
				</div>
				{results && results.length > 0 && (
					<div className="flex shrink-0 items-center gap-1.5 border-b px-2.5 py-1.5">
						<span className="mr-auto truncate text-xs text-muted-foreground">
							{t("{n} results", { n: total })}
						</span>
						<SelectField
							value={filters.order}
							options={orders}
							onChange={(order) => update({ order: order })}
							width="w-36"
							ariaLabel={t("Sort by")}
						/>
						<WithTooltip content={filters.descending ? t("Descending") : t("Ascending")}>
							<Button
								size="icon-sm"
								variant="ghost"
								aria-label={filters.descending ? t("Descending") : t("Ascending")}
								onClick={() => update({ descending: !filters.descending })}
							>
								<Icon
									icon={
										filters.descending
											? "lucide:arrow-down-wide-narrow"
											: "lucide:arrow-up-narrow-wide"
									}
								/>
							</Button>
						</WithTooltip>
					</div>
				)}
				<ScrollArea
					className="min-h-0 flex-1"
					onViewportChange={setViewport}
					data-tutorial="buscar-resultados"
				>
					<ScrollRootContext.Provider value={viewport}>
						{results === null ? (
							<EmptyNotice icon="lucide:search">
								{t("Search by name, in any language, or with Scryfall syntax (t:dragon c:r).")}
							</EmptyNotice>
						) : results.length === 0 ? (
							searching ? (
								<EmptyNotice icon="lucide:loader-2" spinning>
									{t("Searching…")}
								</EmptyNotice>
							) : (
								<EmptyNotice icon="lucide:search-x">{t("No results.")}</EmptyNotice>
							)
						) : (
							<>
								<CardGrid
									cards={results}
									chosen={NONE}
									onPick={(c) => useSearch.getState().openDetails(c.id)}
									columns="grid-cols-[repeat(2,minmax(0,1fr))] sm:grid-cols-[repeat(auto-fill,minmax(140px,1fr))]"
								/>
								{hasMore &&
									(nextPageFailed ? (
										<div className="flex justify-center p-2.5">
											<Button
												size="sm"
												variant="outline"
												onClick={() => void loadNextPage(message)}
											>
												{t("Retry")}
											</Button>
										</div>
									) : (
										// On nearing the end, more are requested.
										<LoadMore onArrive={() => void loadNextPage(message)} count={results.length} />
									))}
							</>
						)}
					</ScrollRootContext.Provider>
				</ScrollArea>
			</div>
			{!withSidebar && (
				<MenuSheet
					isOpen={filtersSheet}
					onClose={() => setFiltersSheet(false)}
					title={t("Filters")}
					footer={<Button onClick={() => setFiltersSheet(false)}>{t("See the results")}</Button>}
				>
					<FiltersPanel />
				</MenuSheet>
			)}
			<CardDetailsDialog />
		</div>
	);
}

async function loadNextPage(message: (e: unknown) => string) {
	try {
		await useSearch.getState().follow();
	} catch (e) {
		toast.error(message(e));
	}
}

/** The end of the list: when it becomes visible, it notifies (and again each time more arrive). */
function LoadMore({ onArrive: onReach, count: howMany }: { onArrive: () => void; count: number }) {
	const [el, setEl] = useState<HTMLDivElement | null>(null);
	const visible = useVisible(el);
	const notify = useRef(onReach);
	notify.current = onReach;
	useEffect(() => {
		if (visible) notify.current();
	}, [visible, howMany]);
	return (
		<div ref={setEl} className="flex justify-center p-2.5">
			<Icon icon="lucide:loader-2" className="size-4 animate-spin text-muted-foreground" />
		</div>
	);
}

function EmptyNotice({
	icon,
	spinning = false,
	children,
}: {
	icon: string;
	spinning?: boolean;
	children: React.ReactNode;
}) {
	return (
		<div className="flex flex-col items-center gap-2.5 px-4 py-16 text-center text-xs text-muted-foreground">
			<Icon icon={icon} className={spinning ? "size-6 animate-spin" : "size-6"} />
			<p className="max-w-80">{children}</p>
		</div>
	);
}
