import { forwardRef, type ReactNode, useState } from "react";
import type { DeckKind } from "@/bindings/DeckKind";
import { Icon } from "@/components/icon";
import { markForTranslation, useLang } from "@/components/language-provider";
import { MenuButton, MenuRow, MenuSheet } from "@/components/menu-sheet";
import { TopBar } from "@/components/top-bar";
import { Button } from "@/components/ui/button";
import {
	DropdownMenu,
	DropdownMenuCheckboxItem,
	DropdownMenuContent,
	DropdownMenuLabel,
	DropdownMenuRadioGroup,
	DropdownMenuRadioItem,
	DropdownMenuSeparator,
	DropdownMenuTrigger,
} from "@/components/ui/dropdown-menu";
import { Input } from "@/components/ui/input";
import { Popover, PopoverContent, PopoverTrigger } from "@/components/ui/popover";
import { Switch } from "@/components/ui/switch";
import { ToggleGroup, ToggleGroupItem } from "@/components/ui/toggle-group";
import { WithTooltip } from "@/components/ui/with-tooltip";
import { COLORS } from "@/features/stats/texts";
import { useTransferUi } from "@/features/transfer/store";
import { TransferButton } from "@/features/transfer/transfer-button";
import { useFormFactor } from "@/lib/form-factor";
import { cn } from "@/lib/utils";
import { useMobileSidebar } from "./mobile-sidebar";
import {
	type ColorMatchMode,
	deckLanguages,
	type GroupBy,
	panelFilterCount,
	type SortOrder,
} from "./organize";
import { DECK_KINDS, FORMATS, LANGUAGES, Pip, TagChip } from "./parts";
import { ascendingByDefault, useAnchor, useFilters, usePrefs } from "./preferences";
import { useLibrary } from "./store";

const SORT_ORDERS: [SortOrder, string][] = [
	["modified", markForTranslation("Modified")],
	["opened", markForTranslation("Opened")],
	["created", markForTranslation("Created")],
	["name", markForTranslation("Name")],
	["cards", markForTranslation("Cards")],
	["price", markForTranslation("Price")],
	["cost", markForTranslation("Average cost")],
	["colors", markForTranslation("Colours")],
];

const GROUP_OPTIONS: [GroupBy, string][] = [
	["none", markForTranslation("No grouping")],
	["tag", markForTranslation("By tag")],
	["color", markForTranslation("By colours")],
	["kind", markForTranslation("By class")],
	["language", markForTranslation("By language")],
];

/** Search, filters, sorting, groups and view. */
export const Toolbar = forwardRef<
	HTMLInputElement,
	{
		actions: ReactNode;
		title: string;
		/** Mobile: the rows (`MenuRow`) of the “⋯”, after “Send / Receive”. */
		menu?: ReactNode;
		/** Mobile: without the title row in portrait too (in landscape, always). */
		inOneRow?: boolean;
	}
>(function Toolbar({ actions, title, menu, inOneRow = false }, searchRef) {
	const { t } = useLang();
	const toolbarAnchor = useAnchor("barra");
	const actionsAnchor = useAnchor("acciones");
	const p = usePrefs();
	const { filters: f, setFilters: updateFilters } = useFilters();
	const { size, horizontal } = useFormFactor();
	const [sheet, setSheet] = useState(false);
	if (size === "movil") {
		// Mobile: the usual top bar (title, the main action and the “⋯” with the secondary ones) and
		// below it the search box with Tags and “Filters and order”, which open sheets.
		const n = panelFilterCount(f);
		const hasTagFilters = f.tags.length > 0 || f.favorites || f.untagged;
		const oneRow = inOneRow || horizontal;
		const actionsAndMenu = (
			<>
				{actions}
				<MenuButton label={t("More actions")} title={title}>
					<MenuRow
						icon="lucide:arrow-left-right"
						text={t("Send / Receive")}
						onClick={() => useTransferUi.getState().openTransfer()}
					/>
					{menu}
				</MenuButton>
			</>
		);
		return (
			<div className="flex min-w-0 shrink-0 flex-col" data-tutorial={toolbarAnchor}>
				{!oneRow && (
					<TopBar title={title} data-tutorial={actionsAnchor}>
						{actionsAndMenu}
					</TopBar>
				)}
				<div className="flex min-w-0 items-center gap-1 border-b px-2 py-1.5">
					<Button
						size="icon-sm"
						variant={hasTagFilters ? "secondary" : "ghost"}
						onClick={() => useMobileSidebar.getState().set(true)}
						aria-label={t("Tags")}
					>
						<Icon icon="lucide:tags" />
					</Button>
					<div className="relative min-w-0 flex-1">
						<Icon
							icon="lucide:search"
							className="pointer-events-none absolute top-1/2 left-2.5 size-3.5 -translate-y-1/2 text-muted-foreground"
						/>
						<Input
							ref={searchRef}
							value={f.text}
							onChange={(e) => updateFilters({ text: e.target.value })}
							placeholder={t("Search decks, cards, notes…")}
							className="h-10 pl-8 text-sm"
							type="search"
						/>
					</div>
					<Button
						size="icon-sm"
						variant={n > 0 ? "secondary" : "ghost"}
						onClick={() => setSheet(true)}
						aria-label={t("Filters and sorting")}
						className="relative"
					>
						<Icon icon="lucide:sliders-horizontal" />
						{n > 0 && (
							<span className="absolute top-0.5 right-0.5 rounded-full bg-primary px-1 text-[10px] leading-4 text-primary-foreground">
								{n}
							</span>
						)}
					</Button>
					{oneRow && (
						<div className="flex shrink-0 items-center gap-1" data-tutorial={actionsAnchor}>
							{actionsAndMenu}
						</div>
					)}
				</div>
				<FiltersAndSortSheet isOpen={sheet} onClose={() => setSheet(false)} />
			</div>
		);
	}
	return (
		<div
			className="flex flex-wrap items-center gap-2 border-b px-3 py-2"
			data-tutorial={toolbarAnchor}
		>
			<WithTooltip content={p.sidebar ? t("Hide tags") : t("Show tags")}>
				<Button
					size="icon-sm"
					variant="ghost"
					onClick={() => p.set({ sidebar: !p.sidebar })}
					aria-label={t("Tags")}
					className={cn(p.sidebar && "text-primary")}
				>
					<Icon icon="lucide:panel-left" />
				</Button>
			</WithTooltip>
			<h2 className="text-sm font-semibold">{title}</h2>
			<div className="relative w-72">
				<Icon
					icon="lucide:search"
					className="pointer-events-none absolute top-2 left-2 size-3.5 text-muted-foreground"
				/>
				<Input
					ref={searchRef}
					value={f.text}
					onChange={(e) => updateFilters({ text: e.target.value })}
					placeholder={t("Search decks, cards, notes…")}
					className="h-7 pl-7 text-xs"
					type="search"
				/>
			</div>
			<FilterPanel />

			<div className="mx-1 h-5 w-px bg-border" />

			<DropdownMenu>
				<DropdownMenuTrigger asChild>
					<Button size="sm" variant="ghost" className="h-7 text-xs">
						{p.ascending ? (
							<Icon icon="lucide:arrow-up-narrow-wide" />
						) : (
							<Icon icon="lucide:arrow-down-wide-narrow" />
						)}
						{t(SORT_ORDERS.find(([o]) => o === p.sort)?.[1] ?? "")}
					</Button>
				</DropdownMenuTrigger>
				<DropdownMenuContent align="start" className="text-xs">
					<DropdownMenuLabel className="text-[10px] text-muted-foreground uppercase">
						{t("Sort by")}
					</DropdownMenuLabel>
					<DropdownMenuRadioGroup
						value={p.sort}
						onValueChange={(v) => {
							const o = v as SortOrder;
							p.set({ sort: o, ascending: ascendingByDefault(o) });
						}}
					>
						{SORT_ORDERS.map(([o, name]) => (
							<DropdownMenuRadioItem key={o} value={o}>
								{t(name)}
							</DropdownMenuRadioItem>
						))}
					</DropdownMenuRadioGroup>
					<DropdownMenuSeparator />
					<DropdownMenuCheckboxItem
						checked={p.ascending}
						onCheckedChange={(v) => p.set({ ascending: v === true })}
					>
						{t("Ascending")}
					</DropdownMenuCheckboxItem>
					<DropdownMenuCheckboxItem
						checked={p.favoritesFirst}
						onCheckedChange={(v) => p.set({ favoritesFirst: v === true })}
					>
						{t("Favourites first")}
					</DropdownMenuCheckboxItem>
				</DropdownMenuContent>
			</DropdownMenu>

			<DropdownMenu>
				<DropdownMenuTrigger asChild>
					<Button
						size="sm"
						variant="ghost"
						className={cn("h-7 text-xs", p.groupBy !== "none" && "text-primary")}
					>
						<Icon icon="lucide:group" />
						{t(GROUP_OPTIONS.find(([a]) => a === p.groupBy)?.[1] ?? "")}
					</Button>
				</DropdownMenuTrigger>
				<DropdownMenuContent align="start" className="text-xs">
					<DropdownMenuRadioGroup
						value={p.groupBy}
						onValueChange={(v) => p.set({ groupBy: v as GroupBy })}
					>
						{GROUP_OPTIONS.map(([a, name]) => (
							<DropdownMenuRadioItem key={a} value={a}>
								{t(name)}
							</DropdownMenuRadioItem>
						))}
					</DropdownMenuRadioGroup>
					{p.groupBy === "tag" && (
						<p className="max-w-56 px-2 py-1.5 text-[10px] leading-snug text-muted-foreground">
							{t("A deck with several tags shows up under each one.")}
						</p>
					)}
				</DropdownMenuContent>
			</DropdownMenu>

			<ToggleGroup
				type="single"
				size="sm"
				variant="outline"
				value={p.view}
				onValueChange={(v) => v && p.set({ view: v as "grid" | "list" })}
			>
				<WithTooltip content={t("Grid")}>
					<ToggleGroupItem value="grid" aria-label={t("Grid")} className="h-7">
						<Icon icon="lucide:layout-grid" />
					</ToggleGroupItem>
				</WithTooltip>
				<WithTooltip content={t("List")}>
					<ToggleGroupItem value="list" aria-label={t("List")} className="h-7">
						<Icon icon="lucide:list" />
					</ToggleGroupItem>
				</WithTooltip>
			</ToggleGroup>
			{p.view === "grid" && (
				<ToggleGroup
					type="single"
					size="sm"
					value={p.size}
					onValueChange={(v) => v && p.set({ size: v as "s" | "m" | "l" })}
					aria-label={t("Size")}
				>
					{(["s", "m", "l"] as const).map((x) => (
						<WithTooltip
							key={x}
							content={x === "s" ? t("Small") : x === "m" ? t("Medium") : t("Large")}
						>
							<ToggleGroupItem
								value={x}
								aria-label={x === "s" ? t("Small") : x === "m" ? t("Medium") : t("Large")}
								className="h-7 w-7 font-mono text-[10px] uppercase"
							>
								{x}
							</ToggleGroupItem>
						</WithTooltip>
					))}
				</ToggleGroup>
			)}
			<div className="ml-auto flex items-center gap-1.5" data-tutorial={actionsAnchor}>
				<TransferButton />
				{actions}
			</div>
		</div>
	);
});

/** The filters dropdown: colors, kind, format, language… */
function FilterPanel() {
	const { t } = useLang();
	const { filters: f } = useFilters();
	const n = panelFilterCount(f);
	return (
		<Popover>
			<PopoverTrigger asChild>
				<Button size="sm" variant={n > 0 ? "secondary" : "ghost"} className="h-7 text-xs">
					<Icon icon="lucide:filter" />
					{t("Filters")}
					{n > 0 && (
						<span className="rounded-full bg-primary px-1.5 text-[10px] text-primary-foreground">
							{n}
						</span>
					)}
				</Button>
			</PopoverTrigger>
			<PopoverContent align="start" className="flex w-80 flex-col gap-3 text-xs">
				<FiltersContent />
			</PopoverContent>
		</Popover>
	);
}

/**
 * What the panel filters: colors, kind, format, language… (in the dropdown and in the mobile
 * sheet).
 */
function FiltersContent() {
	const { t } = useLang();
	const { filters: f, setFilters: updateFilters } = useFilters();
	const details = useLibrary((s) => s.details);
	const n = panelFilterCount(f);
	// The languages present in the library.
	const decks = useLibrary((s) => s.decks);
	const languages = [
		...new Set((decks ?? []).flatMap((d) => deckLanguages(d, details[d.id]))),
	].sort();
	const toggle = <T,>(list: T[], x: T) =>
		list.includes(x) ? list.filter((y) => y !== x) : [...list, x];
	return (
		<>
			<FilterBlock title={t("Colours")}>
				<div className="flex items-center gap-1.5">
					{["W", "U", "B", "R", "G", "C"].map((c) => (
						<button
							type="button"
							key={c}
							onClick={() => updateFilters({ colors: toggle(f.colors, c) })}
							className={cn(
								"rounded-full transition-opacity",
								f.colors.includes(c)
									? "ring-2 ring-primary ring-offset-1 ring-offset-background"
									: "opacity-40 hover:opacity-80",
							)}
							aria-pressed={f.colors.includes(c)}
							aria-label={t(COLORS[c]?.name ?? c)}
						>
							<Pip color={c} className="size-6 text-[11px]" />
						</button>
					))}
				</div>
				<ToggleGroup
					type="single"
					size="sm"
					variant="outline"
					value={f.colorMode}
					onValueChange={(v) => v && updateFilters({ colorMode: v as ColorMatchMode })}
					className="w-full"
				>
					<ToggleGroupItem value="incluye" className="flex-1 text-[11px]">
						{t("Includes them")}
					</ToggleGroupItem>
					<ToggleGroupItem value="exacto" className="flex-1 text-[11px]">
						{t("Exactly")}
					</ToggleGroupItem>
					<ToggleGroupItem value="dentro" className="flex-1 text-[11px]">
						{t("At most")}
					</ToggleGroupItem>
				</ToggleGroup>
				<p className="text-[10px] leading-snug text-muted-foreground">
					{f.colorMode === "incluye"
						? t("Decks that use at least those colours.")
						: f.colorMode === "exacto"
							? t("Decks with exactly that colour identity.")
							: t("Decks that use no other colours (they fit that identity).")}
				</p>
			</FilterBlock>
			<FilterBlock title={t("Class")}>
				<div className="flex flex-wrap gap-1.5">
					{(Object.keys(DECK_KINDS) as DeckKind[]).map((k) => (
						<Button
							key={k}
							size="xs"
							variant={f.kinds.includes(k) ? "default" : "outline"}
							onClick={() => updateFilters({ kinds: toggle(f.kinds, k) })}
						>
							{t(DECK_KINDS[k])}
						</Button>
					))}
				</div>
			</FilterBlock>
			<FilterBlock title={t("Legal in")}>
				<div className="flex flex-wrap gap-1">
					{Object.entries(FORMATS).map(([k, name]) => (
						<Button
							key={k}
							size="xs"
							variant={f.format === k ? "default" : "outline"}
							onClick={() => updateFilters({ format: f.format === k ? null : k })}
						>
							{name}
						</Button>
					))}
				</div>
			</FilterBlock>
			{languages.length > 0 && (
				<FilterBlock title={t("Card language")}>
					<div className="flex flex-wrap gap-1">
						{languages.map((l) => (
							<Button
								key={l}
								size="xs"
								variant={f.language === l ? "default" : "outline"}
								onClick={() => updateFilters({ language: f.language === l ? null : l })}
							>
								{t(LANGUAGES[l] ?? l.toUpperCase())}
							</Button>
						))}
					</div>
				</FilterBlock>
			)}
			<label className="flex items-center justify-between gap-2">
				{t("With cards designed in the app")}
				<Switch
					checked={f.withDesigns}
					onCheckedChange={(v) => updateFilters({ withDesigns: v })}
				/>
			</label>
			<label className="flex items-center justify-between gap-2">
				{t("With custom images")}
				<Switch checked={f.withCustom} onCheckedChange={(v) => updateFilters({ withCustom: v })} />
			</label>
			{n > 0 && (
				<Button
					size="sm"
					variant="ghost"
					className="self-start"
					onClick={() =>
						updateFilters({
							colors: [],
							kinds: [],
							format: null,
							language: null,
							withDesigns: false,
							withCustom: false,
						})
					}
				>
					<Icon icon="lucide:x" />
					{t("Clear these filters")}
				</Button>
			)}
		</>
	);
}

/**
 * **Mobile “Filters and order”**: a sheet with everything that on desktop is spread across
 * dropdowns — sort, group, view and filters — with the same preferences and the same filters.
 */
function FiltersAndSortSheet({ isOpen, onClose }: { isOpen: boolean; onClose: () => void }) {
	const { t } = useLang();
	const p = usePrefs();
	return (
		<MenuSheet
			isOpen={isOpen}
			onClose={onClose}
			title={t("Filters and sorting")}
			bodyClassName="text-sm"
		>
			<FilterBlock title={t("Sort by")}>
				<div className="flex flex-wrap gap-1.5">
					{SORT_ORDERS.map(([o, name]) => (
						<Button
							key={o}
							size="sm"
							variant={p.sort === o ? "default" : "outline"}
							onClick={() => p.set({ sort: o, ascending: ascendingByDefault(o) })}
						>
							{t(name)}
						</Button>
					))}
				</div>
				<label className="flex items-center justify-between gap-2">
					{t("Ascending")}
					<Switch checked={p.ascending} onCheckedChange={(v) => p.set({ ascending: v })} />
				</label>
				<label className="flex items-center justify-between gap-2">
					{t("Favourites first")}
					<Switch
						checked={p.favoritesFirst}
						onCheckedChange={(v) => p.set({ favoritesFirst: v })}
					/>
				</label>
			</FilterBlock>
			<FilterBlock title={t("Group")}>
				<div className="flex flex-wrap gap-1.5">
					{GROUP_OPTIONS.map(([a, name]) => (
						<Button
							key={a}
							size="sm"
							variant={p.groupBy === a ? "default" : "outline"}
							onClick={() => p.set({ groupBy: a })}
						>
							{t(name)}
						</Button>
					))}
				</div>
				{p.groupBy === "tag" && (
					<p className="text-xs leading-snug text-muted-foreground">
						{t("A deck with several tags shows up under each one.")}
					</p>
				)}
			</FilterBlock>
			<FilterBlock title={t("View")}>
				<ToggleGroup
					type="single"
					size="sm"
					variant="outline"
					value={p.view}
					onValueChange={(v) => v && p.set({ view: v as "grid" | "list" })}
					className="w-full"
				>
					<ToggleGroupItem value="grid" className="flex-1 gap-1.5">
						<Icon icon="lucide:layout-grid" />
						{t("Grid")}
					</ToggleGroupItem>
					<ToggleGroupItem value="list" className="flex-1 gap-1.5">
						<Icon icon="lucide:list" />
						{t("List")}
					</ToggleGroupItem>
				</ToggleGroup>
			</FilterBlock>
			<div className="flex flex-col gap-3 border-t pt-4">
				<span className="text-[10px] font-semibold tracking-widest text-muted-foreground uppercase">
					{t("Filters")}
				</span>
				<FiltersContent />
			</div>
		</MenuSheet>
	);
}

function FilterBlock({ title, children }: { title: string; children: ReactNode }) {
	return (
		<div className="flex flex-col gap-1.5">
			<span className="text-[10px] font-semibold tracking-widest text-muted-foreground uppercase">
				{title}
			</span>
			{children}
		</div>
	);
}

/** The active filters, as chips removed with the ×. */
export function ActiveFilters() {
	const { t } = useLang();
	const { filters: f, setFilters: updateFilters, clear } = useFilters();
	const tags = useLibrary((s) => s.tags);
	const chips: { key: string; content: ReactNode; remove: () => void }[] = [];
	if (f.favorites)
		chips.push({
			key: "fav",
			content: t("Favourites"),
			remove: () => updateFilters({ favorites: false }),
		});
	if (f.untagged)
		chips.push({
			key: "sin",
			content: t("Untagged"),
			remove: () => updateFilters({ untagged: false }),
		});
	for (const id of f.tags) {
		const tag = tags.find((x) => x.id === id);
		if (tag)
			chips.push({
				key: `t${id}`,
				content: <TagChip tag={tag} />,
				remove: () => updateFilters({ tags: f.tags.filter((x) => x !== id) }),
			});
	}
	if (f.colors.length > 0)
		chips.push({
			key: "col",
			content: (
				<span className="inline-flex items-center gap-1">
					{f.colorMode === "exacto"
						? t("Exactly")
						: f.colorMode === "dentro"
							? t("At most")
							: t("Includes")}
					{f.colors.map((c) => (
						<Pip key={c} color={c} />
					))}
				</span>
			),
			remove: () => updateFilters({ colors: [] }),
		});
	for (const k of f.kinds)
		chips.push({
			key: `k${k}`,
			content: t(DECK_KINDS[k]),
			remove: () => updateFilters({ kinds: f.kinds.filter((x) => x !== k) }),
		});
	if (f.format)
		chips.push({
			key: "fmt",
			content: t("Legal in {format}", { format: FORMATS[f.format] ?? f.format }),
			remove: () => updateFilters({ format: null }),
		});
	if (f.language) {
		const language = f.language;
		chips.push({
			key: "idi",
			content: t("Language: {i}", { i: t(LANGUAGES[language] ?? language.toUpperCase()) }),
			remove: () => updateFilters({ language: null }),
		});
	}
	if (f.withDesigns)
		chips.push({
			key: "dis",
			content: t("With designed"),
			remove: () => updateFilters({ withDesigns: false }),
		});
	if (f.withCustom)
		chips.push({
			key: "pro",
			content: t("With custom"),
			remove: () => updateFilters({ withCustom: false }),
		});
	if (chips.length === 0) return null;
	return (
		<div className="flex flex-wrap items-center gap-1.5 border-b bg-muted/30 px-3 py-1.5 text-[11px]">
			{chips.map((x) => (
				<span
					key={x.key}
					className="inline-flex items-center gap-1 rounded-full border bg-background py-0.5 pr-0.5 pl-2"
				>
					{x.content}
					<button
						type="button"
						onClick={x.remove}
						className="rounded-full p-0.5 text-muted-foreground hover:bg-accent hover:text-foreground [[data-tactil]_&]:p-2.5"
						aria-label={t("Remove")}
					>
						<Icon icon="lucide:x" className="size-3" />
					</button>
				</span>
			))}
			{chips.length > 1 && (
				<button
					type="button"
					onClick={() => clear()}
					className="text-muted-foreground underline-offset-2 hover:text-foreground hover:underline [[data-tactil]_&]:min-h-11 [[data-tactil]_&]:px-2"
				>
					{t("Clear all")}
				</button>
			)}
		</div>
	);
}
