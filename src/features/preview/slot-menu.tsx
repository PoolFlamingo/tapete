import type { ReactNode } from "react";
import { toast } from "sonner";
import type { CardMarker } from "@/bindings/CardMarker";
import { ContextualContent } from "@/components/contextual-content";
import { Icon } from "@/components/icon";
import { useLang } from "@/components/language-provider";
import {
	ContextMenu,
	ContextMenuItem,
	ContextMenuRadioGroup,
	ContextMenuRadioItem,
	ContextMenuSeparator,
	ContextMenuShortcut,
	ContextMenuSub,
	ContextMenuSubContent,
	ContextMenuSubTrigger,
	ContextMenuTrigger,
} from "@/components/ui/context-menu";
import {
	designIsItsImage,
	designable as isDesignable,
	isUnlinked,
	ownDataOf,
	removeDesign,
} from "@/features/design/groups";
import { LANGUAGES } from "@/features/library/parts";
import { isLinked } from "@/features/variants/link";
import { MARKS } from "@/lib/cards";
import { useDeck } from "@/stores/deck-store";
import { useExperimental } from "@/stores/experimental-store";
import { useUi } from "@/stores/ui-store";
import {
	addAtBlank,
	cardById,
	changeBack,
	createAtBlank,
	duplicateCards,
	exportImage,
	hasBack,
	markCards,
	moveByOne,
	pinCards,
	removeCards,
	replaceImage,
	resetToDeckBack,
	setImageLanguage,
	targetIds,
} from "./card-actions";

/**
 * A card's right-click menu (fabricard screenshot 2). Acts on the selection if the card is in it;
 * otherwise, only on that card (and selects it).
 */
export function SlotMenu({ id, children }: { id: string; children: ReactNode }) {
	const { t, message } = useLang();
	const attempt = (f: () => Promise<void>) => () => {
		f().catch((e) => toast.error(message(e)));
	};
	const onMenuOpenChange = (isOpen: boolean) => {
		if (!isOpen) return;
		const ui = useUi.getState();
		if (!ui.selection.includes(id)) ui.select([id], id);
	};
	const ids = () => targetIds(id);
	const card = cardById(id);
	const several = useUi((s) => s.selection.length > 1 && s.selection.includes(id));
	const isScryfall = card?.source.kind === "scryfall" || card?.source.kind === "token";
	const pinned = card?.locked ?? false;
	const experimental = useExperimental();
	// An unlinked card can be written by hand in an experimental deck, or if it already was.
	const writable =
		!!card && isUnlinked(card) && !!card.front && (experimental || ownDataOf(card) !== null);
	const designable = !!card && (isDesignable(card) || writable);
	const design = () =>
		card && isDesignable(card)
			? useUi.getState().design(id)
			: useUi.getState().open({ kind: "ownCard", id, design: true });
	const removeDesigns = () => {
		const remove = new Set(ids());
		useDeck.getState().setCards((cs) => removeDesign(cs, remove));
	};

	return (
		<ContextMenu onOpenChange={onMenuOpenChange}>
			<ContextMenuTrigger asChild>{children}</ContextMenuTrigger>
			<ContextualContent className="w-72 text-xs">
				{card?.source.kind === "blank" && !several && (
					<>
						<ContextMenuItem onSelect={() => addAtBlank(id)}>
							<Icon icon="lucide:search" />
							{t("Add card from Scryfall…")}
						</ContextMenuItem>
						{experimental && (
							<ContextMenuItem onSelect={() => createAtBlank(id)}>
								<Icon icon="game-icons:erlenmeyer" />
								{t("Create an experimental card…")}
							</ContextMenuItem>
						)}
						<ContextMenuSeparator />
					</>
				)}
				<ContextMenuItem onSelect={() => duplicateCards(ids())}>
					<Icon icon="lucide:copy" />
					{t("Duplicate")}
					<ContextMenuShortcut>Ctrl+D</ContextMenuShortcut>
				</ContextMenuItem>
				<ContextMenuItem
					disabled={several || !card?.front}
					onSelect={() => useUi.getState().open({ kind: "edit", id })}
				>
					<Icon icon="lucide:sliders-horizontal" />
					{t("Edit card")}
				</ContextMenuItem>
				<ContextMenuItem
					disabled={several || !isScryfall}
					onSelect={() => useUi.getState().open({ kind: "variant", id })}
				>
					<Icon icon="lucide:palette" />
					{t("Change printing")}
				</ContextMenuItem>
				<ContextMenuItem
					disabled={several || !isScryfall}
					onSelect={() => useUi.getState().open({ kind: "add", change: id })}
				>
					<Icon icon="lucide:repeat-2" />
					{t("Change card…")}
				</ContextMenuItem>
				{writable && !several && (
					<ContextMenuItem onSelect={() => useUi.getState().open({ kind: "ownCard", id })}>
						<Icon icon="game-icons:erlenmeyer" />
						{t("Card data…")}
					</ContextMenuItem>
				)}
				<ContextMenuItem disabled={several || !designable} onSelect={design}>
					<Icon icon="lucide:brush" />
					{card?.design ? t("Edit design") : t("Design proxy")}
				</ContextMenuItem>
				{card?.design && (several || !designIsItsImage(card)) && (
					<ContextMenuItem onSelect={removeDesigns}>
						<Icon icon="lucide:eraser" />
						{several ? t("Remove the design from the selected cards") : t("Remove design")}
					</ContextMenuItem>
				)}
				{several && (
					<ContextMenuItem
						onSelect={() =>
							useUi.getState().open({ kind: "batchLink", ids: ids(), selectionOnly: true })
						}
					>
						<Icon icon="lucide:link-2" />
						{t("Link selected…")}
					</ContextMenuItem>
				)}
				{card?.source.kind === "custom" && !several && (
					<ContextMenuItem
						disabled={!card.front}
						onSelect={() => useUi.getState().open({ kind: "link", id })}
					>
						<Icon icon="lucide:link-2" />
						{isLinked(card) ? t("Change the link…") : t("Link to a card…")}
					</ContextMenuItem>
				)}
				{card?.source.kind === "custom" && (
					<ContextMenuSub>
						<ContextMenuSubTrigger>
							<Icon icon="lucide:languages" />
							{t("Image language")}
						</ContextMenuSubTrigger>
						<ContextMenuSubContent className="text-xs">
							<ContextMenuRadioGroup
								value={card.meta.imageLang ?? ""}
								onValueChange={(v) => setImageLanguage(ids(), v || null)}
							>
								<ContextMenuRadioItem value="">{t("Not set")}</ContextMenuRadioItem>
								{Object.entries(LANGUAGES).map(([code, name]) => (
									<ContextMenuRadioItem key={code} value={code}>
										{t(name)}
									</ContextMenuRadioItem>
								))}
							</ContextMenuRadioGroup>
						</ContextMenuSubContent>
					</ContextMenuSub>
				)}
				{card && card.source.kind !== "blank" && (
					<ContextMenuSub>
						<ContextMenuSubTrigger>
							<Icon icon="lucide:tag" />
							{t("Mark")}
						</ContextMenuSubTrigger>
						<ContextMenuSubContent className="max-w-64 text-xs">
							<ContextMenuRadioGroup
								value={card.mark ?? ""}
								onValueChange={(v) => markCards(ids(), (v || null) as CardMarker | null)}
							>
								<ContextMenuRadioItem value="">{t("None##feminine")}</ContextMenuRadioItem>
								{(Object.keys(MARKS) as CardMarker[]).map((m) => (
									<ContextMenuRadioItem key={m} value={m}>
										{t(MARKS[m].name)}
									</ContextMenuRadioItem>
								))}
							</ContextMenuRadioGroup>
							<p className="px-2 py-1.5 text-[10px] text-muted-foreground">
								{t(
									"They're printed all the same; they don't count for the deck size, the copy limit or the statistics.",
								)}
							</p>
						</ContextMenuSubContent>
					</ContextMenuSub>
				)}
				<ContextMenuItem disabled={several} onSelect={attempt(() => replaceImage(id, t))}>
					<Icon icon="lucide:image-up" />
					{t("Replace image…")}
				</ContextMenuItem>
				<ContextMenuSub>
					<ContextMenuSubTrigger>
						<Icon icon="lucide:square-stack" />
						{t("Change back")}
					</ContextMenuSubTrigger>
					<ContextMenuSubContent className="text-xs">
						<ContextMenuItem onSelect={attempt(() => changeBack(ids(), t))}>
							<Icon icon="lucide:replace" />
							{t("Choose image…")}
						</ContextMenuItem>
						<ContextMenuItem onSelect={() => resetToDeckBack(ids())}>
							{t("Use the deck's back")}
						</ContextMenuItem>
					</ContextMenuSubContent>
				</ContextMenuSub>
				{card?.front && (
					<ContextMenuSub>
						<ContextMenuSubTrigger disabled={several}>
							<Icon icon="lucide:download" />
							{t("Export image")}
						</ContextMenuSubTrigger>
						<ContextMenuSubContent className="text-xs">
							<ContextMenuItem onSelect={attempt(() => exportImage(id, false, t))}>
								{t("Front…")}
							</ContextMenuItem>
							<ContextMenuItem
								disabled={!hasBack(card)}
								onSelect={attempt(() => exportImage(id, true, t))}
							>
								{t("Back…")}
							</ContextMenuItem>
							<p className="px-2 py-1.5 text-[10px] text-muted-foreground">
								{t(
									"PNG, JPEG, WebP, TIFF or BMP, by the file name's extension. At the PDF quality's DPI and without bleed.",
								)}
							</p>
						</ContextMenuSubContent>
					</ContextMenuSub>
				)}
				<ContextMenuSeparator />
				<ContextMenuItem onSelect={() => moveByOne(ids(), -1)}>
					<Icon icon="lucide:arrow-left" />
					{t("Move earlier")}
				</ContextMenuItem>
				<ContextMenuItem onSelect={() => moveByOne(ids(), 1)}>
					<Icon icon="lucide:arrow-right" />
					{t("Move later")}
				</ContextMenuItem>
				<ContextMenuItem onSelect={() => useUi.getState().open({ kind: "moveTo", ids: ids() })}>
					<Icon icon="lucide:hash" />
					{t("Move to position…")}
				</ContextMenuItem>
				<ContextMenuItem onSelect={() => pinCards(ids(), !pinned)}>
					{pinned ? <Icon icon="lucide:lock-open" /> : <Icon icon="lucide:lock" />}
					{pinned ? t("Unlock##unpin") : t("Lock")}
				</ContextMenuItem>
				<ContextMenuSeparator />
				<ContextMenuItem variant="destructive" onSelect={() => removeCards(ids())}>
					<Icon icon="lucide:trash-2" />
					{several ? t("Delete selected") : t("Delete")}
					<ContextMenuShortcut>Supr</ContextMenuShortcut>
				</ContextMenuItem>
			</ContextualContent>
		</ContextMenu>
	);
}
