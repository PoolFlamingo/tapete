import { Slot } from "radix-ui";
import { type ComponentType, createContext, type ReactNode, useContext, useState } from "react";
import type { DeckKind } from "@/bindings/DeckKind";
import type { DeckSummary } from "@/bindings/DeckSummary";
import { ContextualContent } from "@/components/contextual-content";
import { Icon } from "@/components/icon";
import { useLang } from "@/components/language-provider";
import {
	MenuSheet,
	SheetCheckbox,
	SheetItem,
	SheetSeparator,
	SheetToggle,
	SubSheet,
	SubSheetContent,
	SubSheetRow,
} from "@/components/menu-sheet";
import { ContextMenuToggleItem, DropdownMenuToggleItem } from "@/components/menu-toggle";
import {
	ContextMenu,
	ContextMenuCheckboxItem,
	ContextMenuItem,
	ContextMenuSeparator,
	ContextMenuSub,
	ContextMenuSubContent,
	ContextMenuSubTrigger,
	ContextMenuTrigger,
} from "@/components/ui/context-menu";
import {
	DropdownMenu,
	DropdownMenuCheckboxItem,
	DropdownMenuContent,
	DropdownMenuItem,
	DropdownMenuSeparator,
	DropdownMenuSub,
	DropdownMenuSubContent,
	DropdownMenuSubTrigger,
	DropdownMenuTrigger,
} from "@/components/ui/dropdown-menu";
import { DECK_KIND_NAMES } from "@/features/stats/texts";
import { useGameLists } from "@/features/table/lists/store";
import { useTransferUi } from "@/features/transfer/store";
import { useFormFactor } from "@/lib/form-factor";
import { useDeckName } from "@/lib/use-deck-name";
import { LANGUAGES, TagDot } from "./parts";
import { useLibrary } from "./store";

/**
 * What can be done with decks: the screen provides it. Missing actions do not appear in the menu
 * (the “Play” tab neither renames nor deletes).
 */

/** The formats that can be chosen by hand. */
const DECK_KINDS: DeckKind[] = ["commander", "constructed", "limited"];

export type Actions = {
	open: (id: string) => void;
	properties: (id: string) => void;
	rename?: (d: DeckSummary) => void;
	duplicate?: (d: DeckSummary) => void;
	exportDeck?: (d: DeckSummary) => void;
	remove?: (ids: string[]) => void;
	/** Create a tag and give it to these decks. */
	newTag: (ids: string[]) => void;
	/** The selected decks (if the pressed one is among them, the action applies to all). */
	selection: string[];
};

export const DeckActionsContext = createContext<Actions | null>(null);

function useDeckActions(): Actions {
	const a = useContext(DeckActionsContext);
	if (!a) throw new Error("DeckActionsContext without a provider");
	return a;
}

type MenuPrimitives = {
	Item: ComponentType<{
		onSelect?: () => void;
		variant?: "default" | "destructive";
		disabled?: boolean;
		children: ReactNode;
	}>;
	Separator: ComponentType;
	Sub: ComponentType<{ children: ReactNode }>;
	SubTrigger: ComponentType<{ children: ReactNode }>;
	SubContent: ComponentType<{ className?: string; children: ReactNode }>;
	CheckboxItem: ComponentType<{
		checked?: boolean | "indeterminate";
		onSelect?: (e: Event) => void;
		children: ReactNode;
	}>;
	/** On or off, among rows with an icon (`menu-toggle.tsx`). */
	ToggleItem: MenuPrimitives["CheckboxItem"];
};

const DROPDOWN: MenuPrimitives = {
	Item: DropdownMenuItem,
	Separator: DropdownMenuSeparator,
	Sub: DropdownMenuSub,
	SubTrigger: DropdownMenuSubTrigger,
	SubContent: DropdownMenuSubContent,
	CheckboxItem: DropdownMenuCheckboxItem,
	ToggleItem: DropdownMenuToggleItem,
};

const CONTEXTUAL: MenuPrimitives = {
	Item: ContextMenuItem,
	Separator: ContextMenuSeparator,
	Sub: ContextMenuSub,
	SubTrigger: ContextMenuSubTrigger,
	SubContent: ContextMenuSubContent,
	CheckboxItem: ContextMenuCheckboxItem,
	ToggleItem: ContextMenuToggleItem,
};

/** On mobile the menu is a bottom sheet (`MenuSheet`), like all of them. */
const SHEET: MenuPrimitives = {
	Item: SheetItem,
	Separator: SheetSeparator,
	Sub: SubSheet,
	SubTrigger: SubSheetRow,
	SubContent: SubSheetContent,
	CheckboxItem: SheetCheckbox,
	ToggleItem: SheetToggle,
};

/** What is in a deck's menu (or the selection's, if it is part of it). */
function Items({ deck, M }: { deck: DeckSummary; M: MenuPrimitives }) {
	const { t } = useLang();
	const a = useDeckActions();
	const decks = useLibrary((s) => s.decks) ?? [];
	const tags = useLibrary((s) => s.tags);
	const ids = a.selection.includes(deck.id) && a.selection.length > 1 ? a.selection : [deck.id];
	const several = ids.length > 1;
	const chosen = decks.filter((d) => ids.includes(d.id));
	const allFavorites = chosen.length > 0 && chosen.every((d) => d.pinned);
	const mark = (tag: string): boolean | "indeterminate" => {
		const n = chosen.filter((d) => d.tags.includes(tag)).length;
		return n === 0 ? false : n === chosen.length ? true : "indeterminate";
	};
	const lib = useLibrary.getState();
	const { rename, duplicate, exportDeck, remove } = a;
	return (
		<>
			{!several && (
				<M.Item onSelect={() => a.open(deck.id)}>
					<Icon icon="lucide:folder-open" />
					{t("Open")}
				</M.Item>
			)}
			<M.Item onSelect={() => void lib.favorite(ids, !allFavorites)}>
				{allFavorites ? <Icon icon="lucide:star-off" /> : <Icon icon="lucide:star" />}
				{allFavorites ? t("Remove from favourites") : t("Add to favourites")}
			</M.Item>
			<M.Sub>
				<M.SubTrigger>
					<Icon icon="lucide:tag" />
					{several ? t("Tags for the {n}", { n: ids.length }) : t("Tags")}
				</M.SubTrigger>
				<M.SubContent className="max-h-80 min-w-44 text-xs">
					{tags.map((tag) => {
						const m = mark(tag.id);
						return (
							<M.CheckboxItem
								key={tag.id}
								checked={m}
								onSelect={(e) => {
									// The menu stays open to set several.
									e.preventDefault();
									void lib.tag(ids, m === true ? [] : [tag.id], m === true ? [tag.id] : []);
								}}
							>
								<TagDot color={tag.color} icon={tag.icon} />
								<span className="truncate">{tag.name}</span>
							</M.CheckboxItem>
						);
					})}
					{tags.length > 0 && <M.Separator />}
					<M.Item onSelect={() => a.newTag(ids)}>
						<Icon icon="lucide:plus" />
						{t("New tag…")}
					</M.Item>
				</M.SubContent>
			</M.Sub>
			<M.Sub>
				<M.SubTrigger>
					<Icon icon="lucide:languages" />
					{several ? t("Language of the {n}", { n: ids.length }) : t("Language")}
				</M.SubTrigger>
				<M.SubContent className="max-h-80 min-w-44 text-xs">
					<M.CheckboxItem
						checked={chosen.every((d) => !d.langOverride)}
						onSelect={() => void lib.language(ids, null)}
					>
						{t("Automatic (from the cards)")}
					</M.CheckboxItem>
					<M.Separator />
					{Object.entries(LANGUAGES).map(([code, name]) => (
						<M.CheckboxItem
							key={code}
							checked={
								chosen.length > 0 && chosen.every((d) => d.langOverride === code)
									? true
									: chosen.some((d) => d.langOverride === code)
										? "indeterminate"
										: false
							}
							onSelect={() => void lib.language(ids, code)}
						>
							{t(name)}
						</M.CheckboxItem>
					))}
				</M.SubContent>
			</M.Sub>
			<M.Sub>
				<M.SubTrigger>
					<Icon icon="lucide:swords" />
					{several ? t("Format of the {n}", { n: ids.length }) : t("Format")}
				</M.SubTrigger>
				<M.SubContent className="min-w-44 text-xs">
					<M.CheckboxItem
						checked={chosen.every((d) => !d.kindOverride)}
						onSelect={() => void lib.setKind(ids, null)}
					>
						{t("Automatic (from the cards)")}
					</M.CheckboxItem>
					<M.Separator />
					{DECK_KINDS.map((k) => (
						<M.CheckboxItem
							key={k}
							checked={
								chosen.length > 0 && chosen.every((d) => d.kindOverride === k)
									? true
									: chosen.some((d) => d.kindOverride === k)
										? "indeterminate"
										: false
							}
							onSelect={() => void lib.setKind(ids, k)}
						>
							{t(DECK_KIND_NAMES[k] ?? k)}
						</M.CheckboxItem>
					))}
				</M.SubContent>
			</M.Sub>
			<M.ToggleItem
				checked={
					chosen.length > 0 && chosen.every((d) => d.experimental)
						? true
						: chosen.some((d) => d.experimental)
							? "indeterminate"
							: false
				}
				onSelect={() =>
					void lib.setExperimental(ids, !(chosen.length > 0 && chosen.every((d) => d.experimental)))
				}
			>
				<Icon icon="game-icons:erlenmeyer" />
				{t("Experimental deck")}
			</M.ToggleItem>
			{!several && (
				<>
					<M.Item onSelect={() => a.properties(deck.id)}>
						<Icon icon="lucide:settings-2" />
						{t("Properties…")}
					</M.Item>
					<M.Item onSelect={() => useGameLists.getState().openManager(deck.id)}>
						<Icon icon="lucide:list-checks" />
						{t("Game lists…")}
					</M.Item>
					{rename && (
						<M.Item onSelect={() => rename(deck)}>
							<Icon icon="lucide:pencil" />
							{t("Rename")}
						</M.Item>
					)}
					{duplicate && (
						<M.Item onSelect={() => duplicate(deck)}>
							<Icon icon="lucide:copy" />
							{t("Duplicate")}
						</M.Item>
					)}
					{exportDeck && (
						<M.Item onSelect={() => exportDeck(deck)}>
							<Icon icon="lucide:package-open" />
							{t("Export .tapdeck")}
						</M.Item>
					)}
				</>
			)}
			<M.Item onSelect={() => useTransferUi.getState().openShare(ids)}>
				<Icon icon="lucide:share-2" />
				{t("Share…")}
			</M.Item>
			{remove && (
				<>
					<M.Separator />
					<M.Item variant="destructive" onSelect={() => remove(ids)}>
						<Icon icon="lucide:trash-2" />
						{several ? t("Delete all {n}", { n: ids.length }) : t("Delete")}
					</M.Item>
				</>
			)}
		</>
	);
}

/** The contents of a deck's “⋯” dropdown. */
function DeckMenu({ deck }: { deck: DeckSummary }) {
	return (
		<DropdownMenuContent align="end" className="text-xs">
			<Items deck={deck} M={DROPDOWN} />
		</DropdownMenuContent>
	);
}

/**
 * A deck's “⋯” button with its menu: a dropdown with a mouse and, on mobile, a bottom sheet titled
 * with the deck name.
 */
export function DeckMenuButton({
	deck,
	children,
	title,
}: {
	deck: DeckSummary;
	/** The button (a `Button`); with `asChild` it is used as is as the trigger. */
	children: ReactNode;
	title?: string;
}) {
	const mobile = useFormFactor().size === "phone";
	const deckName = useDeckName();
	const [isOpen, setIsOpen] = useState(false);
	if (mobile)
		return (
			<>
				<Slot.Root onClick={() => setIsOpen(true)} aria-haspopup="dialog">
					{children}
				</Slot.Root>
				<MenuSheet
					isOpen={isOpen}
					onClose={() => setIsOpen(false)}
					title={title ?? deckName(deck.name)}
					noFill
				>
					<Items deck={deck} M={SHEET} />
				</MenuSheet>
			</>
		);
	return (
		<DropdownMenu>
			<DropdownMenuTrigger asChild>{children}</DropdownMenuTrigger>
			<DeckMenu deck={deck} />
		</DropdownMenu>
	);
}

/**
 * The right-click menu around a deck. `deshabilitado`: without it (in the library with a finger,
 * long-pressing selects the deck —`grid-view.tsx`— and the menu is each deck's “⋯” and the one in
 * the selection bar).
 */
export function DeckContextMenu({
	deck,
	children,
	disabled,
}: {
	deck: DeckSummary;
	children: ReactNode;
	disabled?: boolean;
}) {
	return (
		<ContextMenu>
			<ContextMenuTrigger asChild disabled={disabled}>
				{children}
			</ContextMenuTrigger>
			<ContextualContent className="text-xs">
				<Items deck={deck} M={CONTEXTUAL} />
			</ContextualContent>
		</ContextMenu>
	);
}
