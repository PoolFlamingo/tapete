import { useCallback, useEffect, useMemo, useRef, useState } from "react";
import { useDefaultLayout } from "react-resizable-panels";
import { toast } from "sonner";
import type { ArtFraming } from "@/bindings/ArtFraming";
import type { Collection } from "@/bindings/Collection";
import type { DesignLang } from "@/bindings/DesignLang";
import type { PackInfo } from "@/bindings/PackInfo";
import { ConfirmDialog } from "@/components/confirm";
import { Icon } from "@/components/icon";
import { useLang } from "@/components/language-provider";
import { MENU_SHEET_CLASSES, MenuRow, MenuSheet, SheetHeader } from "@/components/menu-sheet";
import { Sheet } from "@/components/sheet";
import { Button } from "@/components/ui/button";
import { Checkbox } from "@/components/ui/checkbox";
import { Dialog } from "@/components/ui/dialog";
import { ResizableHandle, ResizablePanel, ResizablePanelGroup } from "@/components/ui/resizable";
import { WithTooltip } from "@/components/ui/with-tooltip";
import { WithHelp } from "@/components/with-help";
import { SaveIndicator } from "@/features/shell/save-indicator";
import { newId } from "@/lib/deck-ops";
import { useFormFactor } from "@/lib/form-factor";
import { call } from "@/lib/ipc";
import { useDeckName } from "@/lib/use-deck-name";
import { cn } from "@/lib/utils";
import { useDeck } from "@/stores/deck-store";
import { useEditing } from "@/stores/editing-store";
import { useUi } from "@/stores/ui-store";
import { CardList, nameOf } from "./card-list";
import { DesignPreview } from "./design-preview";
import { useDownloadablePacks } from "./downloadable-packs";
import { Form } from "./form";
import { designIsItsImage, groupCards, neighbor, ownDataOf, withVariant } from "./groups";
import { cardColumnWidth, cardHeight } from "./height";
import { MissingPacksNotice } from "./missing-packs-notice";
import { useOriginalFrames } from "./original-frames";
import { renumber, setDesignLanguage } from "./renumber";
import { useDraft } from "./use-draft";
import { useSummary } from "./use-summary";
import { useVisibleHeight } from "./use-visible-height";

/** The “ⓘ” next to a button, as tall as the button with a finger. */
const LARGE_HELP = "[[data-touch]_&]:size-10";

/** The panel handles: thicker with a finger (the 1 px border cannot be grabbed). */
const TOUCH_HANDLE =
	"[[data-touch]_&]:w-2 [[data-touch]_&>div]:h-8 [[data-touch]_&>div]:w-5 [[data-touch]_&_svg]:size-4";

/**
 * **Design**: the third view. On the left, the deck's cards and their status; in the middle, the
 * card as it will come out (painted by Rust); on the right, the form. `Alt+←/→` moves between cards
 * (and, if chosen, between copies: each copy of a card can have its own design).
 *
 * A single screen that changes with the format. On a narrow tablet the card list moves into a sheet
 * (three panels do not fit). On mobile they are the same pieces and the same options, laid out
 * differently: in portrait, the card on top and the form below; in landscape, the card at full
 * height and the form to its right; and the toolbar items, in the “⋯”.
 */
export function DesignScreen() {
	const { t, message } = useLang();
	const cards = useDeck((s) => s.deck?.cards);
	const lang = useDeck((s) => s.deck?.settings.designLang ?? "es");
	const deckId = useDeck((s) => s.deck?.id);
	const rawDeckName = useDeck((s) => s.deck?.name ?? "");
	const displayDeckName = useDeckName();
	// The preview language is the deck's: what you see here is what comes out in the PDF. It goes up
	// when the language change finishes: if fonts were downloaded (Japanese, Korean, Chinese), the
	// preview is requested again with them.
	const [fontsVersion, setFontsVersion] = useState(0);
	const setLang = (l: DesignLang) =>
		void setDesignLanguage(l, t, message).then(() => setFontsVersion((v) => v + 1));
	const designing = useUi((s) => s.designing);
	const { size: sizeClass, touch: isTouch, horizontal } = useFormFactor();
	const mobile = sizeClass === "phone";
	// Three panels only fit on desktop; on a tablet the list comes up in a sheet. Tablet only with a
	// finger (like `app-shell`): a 960–1023 px desktop window with a mouse counts as “tablet” by
	// width and must not change.
	const listInSheet = mobile || (sizeClass === "tablet" && isTouch);
	const [listOpen, setListOpen] = useState(false);
	const [moreOpen, setMoreOpen] = useState(false);
	const layout = useDefaultLayout({
		id: listInSheet ? "tapete.paneles.disenar2" : "tapete.paneles.disenar",
		storage: localStorage,
	});
	const { ref: mobileRef, height, typing } = useVisibleHeight(mobile);
	const groups = useMemo(() => groupCards(cards ?? []), [cards]);
	const group = useMemo(
		() => groups.find((g) => g.cards.some((c) => c.id === designing)) ?? null,
		[groups, designing],
	);
	const [face, setFace] = useState(0);
	const [onlyThis, setOnlyThis] = useState(false);
	const [collections, setCollections] = useState<Collection[]>([]);
	const [packs, setPacks] = useState<PackInfo[]>([]);
	const [symbols, setSymbols] = useState<number | null>(null);
	const resources = useMemo(
		() => ({ collectionList: collections, packs, symbolList: symbols, fontsVersion: fontsVersion }),
		[collections, packs, symbols, fontsVersion],
	);
	const byCopies = useUi((s) => s.designCopies);
	// The copy being designed is the card that `disenando` points to.
	const copy = Math.max(0, group?.cards.findIndex((c) => c.id === designing) ?? 0);
	const b = useDraft(group, face, lang, copy, resources);
	const summary = useSummary(b.design, face, lang);
	const dialog = useUi((s) => s.dialog);

	// Collections and packs (reloaded on closing their dialogs and after downloading the original
	// frames).
	const originalsVersion = useOriginalFrames((s) => s.version);
	const downloadablesVersion = useDownloadablePacks((s) => s.version);
	useEffect(() => {
		void downloadablesVersion;
		call("collection_list", {})
			.then(setCollections)
			.catch(() => {});
		call("packs_list", {})
			.then(setPacks)
			.catch(() => {});
	}, [dialog, originalsVersion, downloadablesVersion]);

	// The first time, the mana symbols (downloaded if missing).
	useEffect(() => {
		call("symbols_status", { refresh: false })
			.then((s) => {
				// Just downloaded: the preview is painted again with them.
				setSymbols(s.date);
				if (s.loaded === 0)
					toast.warning(t("No mana symbols: an internet connection is needed the first time."));
			})
			.catch(() => {});
	}, [t]);

	// When the card changes, face 0.
	useEffect(() => {
		setFace(0);
		// With separate copies, only the current copy is saved.
		setOnlyThis(useUi.getState().designCopies);
	}, [group?.key]);

	const eligible = useMemo(() => groups.filter((g) => g.linked), [groups]);
	// With no card chosen (entering from the bar), the first one that can be designed.
	useEffect(() => {
		if (!group && eligible[0]?.cards[0]) useUi.getState().design(eligible[0].cards[0].id);
	}, [group, eligible]);
	const go = useCallback(
		(id: string) => {
			// Within the same card it is another copy: only that one is saved.
			if (group?.cards.some((c) => c.id === id)) setOnlyThis(true);
			useUi.getState().design(id);
		},
		[group],
	);
	// Moving to the next card and nothing else: only after saving (“Save and next”).
	const advance = useCallback(
		(dir: 1 | -1) => {
			const id = neighbor(eligible, designing, dir, byCopies);
			if (id) go(id);
		},
		[eligible, designing, byCopies, go],
	);

	// What will be done, after saving or discarding, when leaving a card with unsaved changes.
	const [pending, setPending] = useState<(() => void) | null>(null);
	const jumpTo = (id: string) => {
		if (b.changed) return setPending(() => () => go(id));
		go(id);
	};
	// The arrows (the bar and Alt+←/→) ask too.
	const advanceWithWarning = useCallback(
		(dir: 1 | -1) => {
			const id = neighbor(eligible, designing, dir, byCopies);
			if (!id) return;
			if (b.changed) setPending(() => () => go(id));
			else go(id);
		},
		[eligible, designing, byCopies, go, b.changed],
	);
	useEffect(() => {
		const onKey = (e: KeyboardEvent) => {
			if (!e.altKey) return;
			if (e.key === "ArrowRight") advanceWithWarning(1);
			if (e.key === "ArrowLeft") advanceWithWarning(-1);
		};
		window.addEventListener("keydown", onKey);
		return () => window.removeEventListener("keydown", onKey);
	}, [advanceWithWarning]);

	// Saves the card (and the copies involved); `false` if it could not be saved.
	const saveCard = async () => {
		const ok = await b.save(!onlyThis);
		if (ok) useUi.getState().announce(t("Design saved"));
		return ok;
	};
	const save = async (next: boolean) => {
		if ((await saveCard()) && next) advance(1);
	};
	// With unsaved changes, the other screens (switching view, closing the app) know how to save this
	// card through here.
	const saveNow = useRef<() => Promise<boolean>>(async () => false);
	saveNow.current = saveCard;
	const hasChanges = b.changed;
	useEffect(() => {
		if (!hasChanges) return;
		useEditing.getState().set({ save: () => saveNow.current() });
		return () => useEditing.getState().set(null);
	}, [hasChanges]);

	// The second part of an adventure or a flip card shows the art of the first one: moving it moves
	// that one.
	const artFace = summary?.ownArt === false ? 0 : face;
	const framing = (framing: ArtFraming) =>
		b.change((d) => {
			const art = d.faces[artFace]?.art;
			if (!art) return d;
			return {
				...d,
				faces: d.faces.map((x, i) => (i === artFace ? { ...x, art: { ...art, framing } } : x)),
			};
		});

	// Another copy of the card with this one's design, marked as a design variant (it prints, but
	// does not count towards the deck), and on to designing it.
	const createVariant = async () => {
		const current = group?.cards[copy];
		if (!current) return;
		// What has been done so far is saved first, so that the variant starts from it.
		if (b.changed && !(await b.save(false))) return;
		const id = newId();
		useDeck.getState().setCards((cs) => withVariant(cs, current.id, id));
		setOnlyThis(true);
		useUi.getState().design(id);
		useUi
			.getState()
			.announce(t("Variant created (copy {n})", { n: (group?.cards.length ?? 0) + 1 }));
	};

	const copies = group?.cards.length ?? 0;
	const current = group?.cards[copy];
	const hasDesign = !!current?.design;
	const own = !!current && ownDataOf(current) !== null;
	// Its data goes into the design that is saved: what is being done is saved first.
	const editData = async () => {
		if (!current || (b.changed && !(await b.save(!onlyThis)))) return;
		useUi.getState().open({ kind: "ownCard", id: current.id });
	};
	const currentName = group ? nameOf(group, lang, t("Unnamed card")) : t("Deck cards");

	// The pieces that on desktop go in the form footer and on mobile in the “This card” sheet.
	const copiesRow = group && (
		<div className="flex flex-wrap items-center gap-1.5">
			{copies > 1 && (
				<>
					<span className="text-xs text-muted-foreground">{t("Copy:")}</span>
					{group.cards.map((c, i) => (
						<Button
							key={c.id}
							size="sm"
							variant={i === copy ? "secondary" : "ghost"}
							className="h-6 min-w-6 px-1.5"
							onClick={() => {
								if (i === copy) return;
								setMoreOpen(false);
								jumpTo(c.id);
							}}
							aria-label={t("Copy {n}", { n: i + 1 })}
							aria-pressed={i === copy}
						>
							{i + 1}
						</Button>
					))}
				</>
			)}
			<WithHelp
				className={cn(!mobile && "[[data-touch]_&]:ml-auto")}
				helpClassName={LARGE_HELP}
				content={t(
					"Adds another copy of this card with a copy of this design, marked as a design variant: it is printed but does not count towards the deck. What you have so far is saved first.",
				)}
			>
				<Button
					size="sm"
					variant="outline"
					className={cn(!mobile && "ml-auto")}
					onClick={() => {
						setMoreOpen(false);
						void createVariant();
					}}
					disabled={b.saving}
				>
					<Icon icon="lucide:copy-plus" />
					{t("Create variant")}
				</Button>
			</WithHelp>
		</div>
	);
	const copyOptions = copies > 1 && (
		<>
			<label className="flex items-center gap-2 text-xs">
				<Checkbox checked={onlyThis} onCheckedChange={(v) => setOnlyThis(v === true)} />
				{t("Only this copy (there are {n})", { n: copies })}
			</label>
			<label className="flex items-center gap-2 text-xs">
				<Checkbox
					checked={byCopies}
					onCheckedChange={(v) => {
						useUi.getState().setPreference("designCopies", v === true);
						setOnlyThis(v === true);
					}}
				/>
				{t("Also step through copies with the arrows")}
			</label>
		</>
	);
	const removeButton = hasDesign && !(current && designIsItsImage(current)) && (
		<WithHelp
			helpClassName={LARGE_HELP}
			content={t("Removes the design and leaves the card as it was.")}
		>
			<Button
				size="sm"
				variant="ghost"
				onClick={() => {
					setMoreOpen(false);
					b.remove(!onlyThis);
				}}
			>
				<Icon icon="lucide:trash-2" />
				{t("Remove design")}
			</Button>
		</WithHelp>
	);
	const discardButton = (
		<WithTooltip content={t("Discard the changes")}>
			<Button
				size="sm"
				variant="ghost"
				onClick={b.discard}
				disabled={!b.changed}
				aria-label={t("Discard the changes")}
			>
				<Icon icon="lucide:undo-2" />
			</Button>
		</WithTooltip>
	);
	const saveButtons = (
		<>
			<Button
				size="sm"
				variant="outline"
				className={cn(mobile && "flex-1")}
				onClick={() => save(false)}
				disabled={b.saving}
			>
				{b.saving ? (
					<Icon icon="lucide:loader-2" className="animate-spin" />
				) : (
					<Icon icon="lucide:save" />
				)}
				{t("Save")}
			</Button>
			<Button
				size="sm"
				className={cn(mobile && "flex-1")}
				onClick={() => save(true)}
				disabled={b.saving}
			>
				{t("Save and next")}
			</Button>
		</>
	);

	const designPreview = (
		<div className="flex h-full min-h-0 flex-col">
			<MissingPacksNotice deckId={deckId} className="m-2.5 mb-0 shrink-0" />
			<div className="min-h-0 flex-1">
				<DesignPreview
					design={b.design}
					fingerprint={b.fingerprint}
					upToDate={b.upToDate}
					resources={resources}
					notices={b.notices}
					lang={lang}
					setLang={setLang}
					face={face}
					setFace={setFace}
					artFace={artFace}
					onFraming={framing}
					loading={b.loading}
					printedFaces={summary?.printedFaces ?? 1}
					compact={mobile}
				/>
			</div>
		</div>
	);
	const noCard = (
		<div className="flex h-full items-center justify-center p-6 text-center text-xs text-muted-foreground">
			{b.loading ? (
				<Icon icon="lucide:loader-2" className="size-5 animate-spin" />
			) : (
				t("Pick a card from the list to design it.")
			)}
		</div>
	);

	// What opens on top: the question about leaving with changes, and the sheets.
	const overlay = (
		<>
			<Dialog open={listOpen} onOpenChange={setListOpen}>
				{listOpen && (
					<Sheet
						side={mobile ? "bottom" : "right"}
						className={cn(MENU_SHEET_CLASSES, mobile && "h-[85dvh]")}
					>
						<SheetHeader
							title={t("Deck cards")}
							description={t("Choose the card you want to design.")}
						/>
						<div className="min-h-0 flex-1 p-3 pb-[max(0.75rem,env(safe-area-inset-bottom))]">
							<CardList
								groups={groups}
								chosen={group?.key ?? null}
								onPick={(g) => {
									setListOpen(false);
									if (g.cards[0]) jumpTo(g.cards[0].id);
								}}
							/>
						</div>
					</Sheet>
				)}
			</Dialog>
			{/* Mobile: what is in the desktop toolbar, and the copies of the card. */}
			<MenuSheet
				isOpen={moreOpen}
				onClose={() => setMoreOpen(false)}
				title={t("Card options")}
				noFill
			>
				{b.design && (
					<div className="flex flex-col gap-3 border-b px-4 pt-2 pb-3">
						{copiesRow}
						{copyOptions}
						{removeButton && <div className="flex items-center gap-1">{removeButton}</div>}
					</div>
				)}
				<span className="px-4 pt-3 pb-1 text-[10px] font-semibold tracking-widest text-muted-foreground uppercase">
					{t("The whole deck")}
				</span>
				<MenuRow
					icon="lucide:hash"
					text={t("Renumber")}
					detail={t("Renumbers the cards in deck order (hand-written numbers stay).")}
					onClick={() => renumber(t, message)}
					disabled={!cards?.some((c) => c.design)}
				/>
				<MenuRow
					icon="lucide:wand-2"
					text={t("Design the deck")}
					onClick={() => useUi.getState().open({ kind: "designDeck" })}
				/>
				<MenuRow
					icon="lucide:image-down"
					text={t("Export images")}
					onClick={() => useUi.getState().open({ kind: "exportPng" })}
					disabled={!cards?.some((c) => c.design)}
				/>
				<MenuRow
					icon="lucide:library"
					text={t("Collections")}
					onClick={() => useUi.getState().open({ kind: "collections" })}
				/>
				<MenuRow
					icon="lucide:sliders-horizontal"
					text={t("Fonts, frames and symbols")}
					onClick={() => useUi.getState().open({ kind: "designResources" })}
				/>
			</MenuSheet>
			<ConfirmDialog
				isOpen={!!pending}
				onClose={() => setPending(null)}
				title={t("Discard the changes?")}
				description={t("This card has unsaved changes.")}
				action={t("Discard")}
				destructive
				onConfirm={() => {
					pending?.();
				}}
				alternativeAction={{
					text: t("Save and continue"),
					onClick: async () => {
						const ok = await saveNow.current();
						if (ok) pending?.();
						return ok;
					},
				}}
			/>
		</>
	);

	// ── Mobile: in portrait, the card on top; in landscape, the card at full height.
	if (mobile) {
		const bar = (
			<div
				className={cn(
					"flex shrink-0 items-center gap-0.5 border-b px-1 py-0.5",
					// In landscape with the keyboard, every row counts: the field comes first.
					horizontal && "col-start-2 row-start-1 [[data-keyboard]_&]:hidden",
				)}
				data-tutorial="design-bar"
			>
				<Button
					size="sm"
					variant="ghost"
					onClick={() => advanceWithWarning(-1)}
					aria-label={t("Previous card")}
				>
					<Icon icon="lucide:chevron-left" />
				</Button>
				<button
					type="button"
					onClick={() => setListOpen(true)}
					aria-label={t("Deck cards")}
					className="flex h-11 min-w-0 flex-1 items-center gap-1.5 rounded-md px-1.5 text-left outline-none focus-visible:ring-[3px] focus-visible:ring-ring/50"
				>
					<span className="flex min-w-0 flex-1 flex-col leading-tight">
						<span className="truncate text-xs font-medium">{currentName}</span>
						<span className="truncate text-[10px] text-muted-foreground">
							{displayDeckName(rawDeckName)}
						</span>
					</span>
					<Icon icon="lucide:chevron-down" className="size-4 shrink-0 text-muted-foreground" />
				</button>
				<Button
					size="sm"
					variant="ghost"
					onClick={() => advanceWithWarning(1)}
					aria-label={t("Next card")}
				>
					<Icon icon="lucide:chevron-right" />
				</Button>
				<span className="flex size-7 shrink-0 items-center justify-center">
					<SaveIndicator compact />
				</span>
				<Button
					size="sm"
					variant="ghost"
					onClick={() => setMoreOpen(true)}
					aria-label={t("Card options")}
				>
					<Icon icon="lucide:ellipsis" />
				</Button>
			</div>
		);
		const form = (
			<div className={cn("min-h-0 min-w-0", horizontal && "col-start-2 row-start-2")}>
				{b.design ? (
					<Form
						design={b.design}
						change={b.change}
						face={face}
						setFace={setFace}
						collections={collections}
						packs={packs}
						onCollection={(c) => setCollections((cs) => cs.map((x) => (x.id === c.id ? c : x)))}
						summary={summary}
						own={own}
						onEditData={editData}
					/>
				) : (
					noCard
				)}
			</div>
		);
		// With the keyboard up there is no saving: it is removed so you can see what you type.
		const footer = b.design && (
			<div
				className={cn(
					"flex shrink-0 items-center gap-1.5 border-t p-1.5 [[data-keyboard]_&]:hidden",
					horizontal && "col-start-2 row-start-3",
				)}
				data-tutorial="design-footer"
			>
				{discardButton}
				{saveButtons}
			</div>
		);
		// A single grid for both orientations: with two trees, rotating the phone mounted the form
		// again and went back to the first tab.
		return (
			<div ref={mobileRef} className="relative h-full">
				<div
					className={cn(
						"absolute inset-x-0 top-0 grid",
						horizontal
							? "grid-cols-[auto_minmax(0,1fr)] grid-rows-[auto_minmax(0,1fr)_auto]"
							: "grid-cols-[minmax(0,1fr)] grid-rows-[auto_auto_minmax(0,1fr)_auto]",
					)}
					style={{ height: height ?? "100%" }}
				>
					{bar}
					<div
						className={cn(
							"min-h-0 min-w-0",
							horizontal ? "col-start-1 row-span-3 row-start-1 border-r" : "border-b",
						)}
						style={
							horizontal
								? { width: height ? cardColumnWidth(height) : "45vw" }
								: { height: height ? cardHeight(height, typing) : "40vh" }
						}
					>
						{designPreview}
					</div>
					{form}
					{footer}
				</div>
				{overlay}
			</div>
		);
	}

	return (
		<div className="flex h-full flex-col">
			<div
				className="flex shrink-0 items-center gap-2 border-b px-3 py-1.5 [[data-touch]_&]:flex-wrap"
				data-tutorial="design-bar"
			>
				{listInSheet && (
					<Button size="sm" variant="outline" onClick={() => setListOpen(true)}>
						<Icon icon="lucide:layers" />
						{t("Deck cards")}
					</Button>
				)}
				<Button
					size="sm"
					variant="ghost"
					onClick={() => advanceWithWarning(-1)}
					aria-label={t("Previous card")}
				>
					<Icon icon="lucide:chevron-left" />
				</Button>
				<Button
					size="sm"
					variant="ghost"
					onClick={() => advanceWithWarning(1)}
					aria-label={t("Next card")}
				>
					<Icon icon="lucide:chevron-right" />
				</Button>
				{/* The keyboard arrows do not exist with a finger. */}
				{!isTouch && <span className="text-[11px] text-muted-foreground">Alt+← / Alt+→</span>}
				<div className="ml-auto flex items-center gap-1.5 [[data-touch]_&]:flex-wrap">
					<WithHelp
						helpClassName={LARGE_HELP}
						content={t("Renumbers the cards in deck order (hand-written numbers stay).")}
					>
						<Button
							size="sm"
							variant="ghost"
							onClick={() => renumber(t, message)}
							disabled={!cards?.some((c) => c.design)}
						>
							<Icon icon="lucide:hash" />
							{t("Renumber")}
						</Button>
					</WithHelp>
					<Button
						size="sm"
						variant="ghost"
						onClick={() => useUi.getState().open({ kind: "designDeck" })}
					>
						<Icon icon="lucide:wand-2" />
						{t("Design the deck")}
					</Button>
					<Button
						size="sm"
						variant="ghost"
						onClick={() => useUi.getState().open({ kind: "exportPng" })}
						disabled={!cards?.some((c) => c.design)}
					>
						<Icon icon="lucide:image-down" />
						{t("Export images")}
					</Button>
					<Button
						size="sm"
						variant="ghost"
						onClick={() => useUi.getState().open({ kind: "collections" })}
					>
						{t("Collections")}
					</Button>
					<Button
						size="sm"
						variant="ghost"
						onClick={() => useUi.getState().open({ kind: "designResources" })}
					>
						<Icon icon="lucide:sliders-horizontal" />
						{t("Fonts, frames and symbols")}
					</Button>
				</div>
			</div>
			<ResizablePanelGroup
				key={listInSheet ? "two" : "three"}
				orientation="horizontal"
				defaultLayout={layout.defaultLayout}
				onLayoutChanged={layout.onLayoutChanged}
				resizeTargetMinimumSize={{ coarse: 44, fine: 10 }}
				className="min-h-0 flex-1"
			>
				{!listInSheet && (
					<>
						<ResizablePanel id="list" defaultSize="22" minSize={220}>
							<CardList
								groups={groups}
								chosen={group?.key ?? null}
								onPick={(g) => g.cards[0] && jumpTo(g.cards[0].id)}
							/>
						</ResizablePanel>
						<ResizableHandle withHandle className={TOUCH_HANDLE} />
					</>
				)}
				<ResizablePanel id="preview" minSize={320}>
					{designPreview}
				</ResizablePanel>
				<ResizableHandle withHandle className={TOUCH_HANDLE} />
				<ResizablePanel id="form" defaultSize={listInSheet ? "40" : "30"} minSize={300}>
					{b.design ? (
						<div className="flex h-full flex-col">
							<div className="min-h-0 flex-1">
								<Form
									design={b.design}
									change={b.change}
									face={face}
									setFace={setFace}
									collections={collections}
									packs={packs}
									onCollection={(c) =>
										setCollections((cs) => cs.map((x) => (x.id === c.id ? c : x)))
									}
									summary={summary}
									own={own}
									onEditData={editData}
								/>
							</div>
							<div
								className="flex shrink-0 flex-col gap-2 border-t p-2.5"
								data-tutorial="design-footer"
							>
								{copiesRow}
								{copyOptions}
								<div className="flex items-center gap-1.5 [[data-touch]_&]:flex-wrap">
									{removeButton}
									{discardButton}
									<div className="ml-auto flex gap-1.5">{saveButtons}</div>
								</div>
							</div>
						</div>
					) : (
						noCard
					)}
				</ResizablePanel>
			</ResizablePanelGroup>
			{overlay}
		</div>
	);
}
