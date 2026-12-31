import { type ReactNode, type RefObject, useEffect, useRef, useState } from "react";
import { type PanelImperativeHandle, useDefaultLayout, usePanelRef } from "react-resizable-panels";
import { ConfirmDialog } from "@/components/confirm";
import { Icon } from "@/components/icon";
import { useLang } from "@/components/language-provider";
import { Logo } from "@/components/logo";
import { ResizeHandle } from "@/components/resize-handle";
import { Sheet } from "@/components/sheet";
import { Button } from "@/components/ui/button";
import { Dialog, DialogTitle } from "@/components/ui/dialog";
import { Input } from "@/components/ui/input";
import { ResizablePanel, ResizablePanelGroup } from "@/components/ui/resizable";
import { ToggleGroup, ToggleGroupItem } from "@/components/ui/toggle-group";
import { WithTooltip } from "@/components/ui/with-tooltip";
import { watchActivity } from "@/features/friends/activity";
import { FriendsButton } from "@/features/friends/friends-button";
import { FriendNoticeTexts, FriendsDialog } from "@/features/friends/friends-dialog";
import { useIncomingLinks } from "@/features/friends/links";
import { useOpenDeckFile } from "@/features/library/open-deck-file";
import { UsageStart } from "@/features/settings/about";
import { SettingsDialog } from "@/features/settings/settings-dialog";
import { FpsCounter } from "@/features/table/fps";
import { GameListsDialogs } from "@/features/table/lists/game-lists";
import { TransferDialogs } from "@/features/transfer/transfer-dialogs";
import { Tutorial, useInitialTutorial } from "@/features/tutorial/tutorial";
import { registerBack, setDefaultBack } from "@/lib/back";
import { pendingItems } from "@/lib/close-guard";
import { useFormFactor } from "@/lib/form-factor";
import { hookKeyboard } from "@/lib/keyboard";
import { useDeckName } from "@/lib/use-deck-name";
import { cn } from "@/lib/utils";
import { useDeck } from "@/stores/deck-store";
import { useEditing } from "@/stores/editing-store";
import { startFriends } from "@/stores/friends-store";
import { useUi, type View } from "@/stores/ui-store";
import { UpdateButton, UpdateDot, useSettingsNotice } from "./auto-update";
import { ConfirmClose } from "./confirm-close";
import { type DeckSubtab, DeckTabs, MobileBottomBar, MoreSheet } from "./mobile-bar";
import { SaveIndicator } from "./save-indicator";
import { useScrollPerView } from "./scroll-per-view";
import { backDestination, defaultBackAction } from "./shell-back";
import { useTableFullscreen } from "./table-fullscreen";
import { TrayMenu } from "./tray-menu";
import { WindowControls } from "./window-controls";

/**
 * The app frame, like fabricard: top bar and, below it, three resizable panels — the card list on
 * the left, the pages in the middle and the export settings on the right. The widths are
 * remembered.
 *
 * A single interface that changes layout according to the form factor (`lib/form-factor.ts`): on
 * **desktop** it is the usual one; on **tablet** (under 1024 px) the same header, more compact,
 * Deck with two panels and Export in a side sheet; on **mobile**, a top bar with the deck name, a
 * tab bar at the bottom (Play, Library, Deck, Design, Search and More) and Deck split into three
 * tabs (List, Sheets, Export). With a game open on mobile both bars hide and the table takes the
 * screen (`table-fullscreen.ts`).
 */
export function AppShell({
	left: leftPanel,
	center: centered,
	right: rightPanel,
	library,
	search: searchRef,
	design,
	table,
}: {
	left: ReactNode;
	center: ReactNode;
	right: ReactNode;
	library: ReactNode;
	search: ReactNode;
	design: ReactNode;
	table: ReactNode;
}) {
	const lang = useLang();
	const { t } = lang;
	const { size, touch, horizontal } = useFormFactor();
	const mobile = size === "phone";
	// The tablet layout (compact header, two panels and Export in a sheet) is for the finger: a
	// narrow desktop window, with a mouse, keeps the usual three panels.
	const tablet = size === "tablet" && touch;
	const view = useUi((s) => s.view);
	const setView = useUi((s) => s.setView);
	const [settings, setSettingsOpen] = useState(false);
	const [more, setMoreOpen] = useState(false);
	const [exportDeck, setExportOpen] = useState(false);
	const [subtab, setSubtab] = useState<DeckSubtab>("list");
	const settingsNotice = useSettingsNotice();
	const layout = useDefaultLayout({ id: "tapete.paneles", storage: localStorage });
	const tabletLayout = useDefaultLayout({
		id: "tapete.paneles-tableta",
		storage: localStorage,
	});
	// The side panels of Deck fold away on their own (Pablo, 2026-12-13): with the buttons of the bar
	// or by dragging the separator past their minimum. The folded state is part of the remembered
	// layout (size 0), so it comes back as it was left.
	const leftRef = usePanelRef();
	const rightRef = usePanelRef();
	const [leftFolded, setLeftFolded] = useState(false);
	const [rightFolded, setRightFolded] = useState(false);
	const tutorial = useUi((s) => s.tutorial);
	// The Deck tour points at both panels: they are unfolded before it starts.
	useEffect(() => {
		if (tutorial !== "deck") return;
		leftRef.current?.expand();
		rightRef.current?.expand();
	}, [tutorial, leftRef, rightRef]);
	const tableFullscreen = useTableFullscreen();
	useInitialTutorial();
	useEffect(() => startFriends(), []);
	useEffect(() => watchActivity(), []);
	const mainRef = useRef<HTMLElement>(null);
	useScrollPerView(mobile && view === "deck" ? `deck:${subtab}` : view, mainRef);
	// Leaving “Design” with the card unsaved asks, and it can be saved right there (as on changing
	// card). On mobile there is no question: it saves itself, as when going to the background
	// (`lib/lifecycle.ts`).
	const [leaveDesign, setLeaveDesign] = useState<(() => void) | null>(null);
	const changeView = (v: View) => {
		if (v === view) return;
		if (view === "design" && useEditing.getState().pending) {
			if (mobile) {
				void (async () => {
					const ok = (await useEditing.getState().pending?.save()) ?? true;
					if (ok) setView(v);
				})();
				return;
			}
			setLeaveDesign(() => () => setView(v));
			return;
		}
		setView(v);
	};

	useIncomingLinks(() => changeView("table"));
	// A .tapdeck that another app opens with this one (Android).
	useOpenDeckFile();

	// The on-screen keyboard does not cover what is being typed (`--visible-height`).
	useEffect(() => (touch ? hookKeyboard() : undefined), [touch]);

	// Android's “back” button (`lib/back.ts`). Before this, the top layer (dialog, sheet, menu) and
	// whatever the screens handle with their panels (the table) have already been closed. Here: from
	// Design it goes back to Deck and, anywhere else, “press again to exit”.
	const change = useRef(changeView);
	change.current = changeView;
	const texts = useRef(t);
	texts.current = t;
	useEffect(() => {
		if (!touch) return;
		const unlisten = registerBack(() => {
			const destination = backDestination(useUi.getState().view);
			if (!destination) return false;
			change.current(destination);
			return true;
		});
		setDefaultBack(
			defaultBackAction(
				() => texts.current("Press again to exit"),
				() => {
					const p = pendingItems();
					return p.job !== null || p.updating
						? texts.current("A job is running; wait for it to finish.")
						: null;
				},
			),
		);
		return () => {
			unlisten();
			setDefaultBack(null);
		};
	}, [touch]);

	const screenSize = (
		<>
			<SettingsDialog open={settings} onOpenChange={setSettingsOpen} />
			<FriendsDialog />
			<FriendNoticeTexts />
			<UsageStart />
			<Tutorial />
			<TransferDialogs />
			<GameListsDialogs />
			<ConfirmClose />
			<TrayMenu onView={changeView} />
			<ConfirmDialog
				isOpen={!!leaveDesign}
				onClose={() => setLeaveDesign(null)}
				title={t("Discard the changes?")}
				description={t("This card has unsaved changes.")}
				action={t("Discard")}
				destructive
				onConfirm={() => leaveDesign?.()}
				alternativeAction={{
					text: t("Save and continue"),
					onClick: async () => {
						const ok = (await useEditing.getState().pending?.save()) ?? true;
						if (ok) leaveDesign?.();
						return ok;
					},
				}}
			/>
		</>
	);

	// Height: on desktop `svh`, as always. On touch, that of `#root` (which already subtracts the
	// safe areas) and, with the keyboard open, as far as what is visible reaches (`--visible-height`,
	// `lib/keyboard.ts`).
	const rootClasses = cn(
		"flex h-svh flex-col bg-background text-foreground",
		"[[data-touch]_&]:h-[min(100%,calc(var(--visible-height,100dvh)-env(safe-area-inset-top)))]",
	);

	if (mobile) {
		return (
			// `overflow-clip`: nothing inside (a bar that does not fit, a grid) can widen the document
			// and create horizontal scrolling of the whole screen. It is `clip` and not `hidden` so that
			// it is not a scroll container the browser can move when focusing something.
			<div className={cn(rootClasses, "w-full overflow-clip", horizontal && "flex-row")}>
				<div className="flex min-h-0 min-w-0 flex-1 flex-col">
					{/* Design does not have it: its own bar says the deck and whether it is saved. */}
					{!tableFullscreen && view === "deck" && (
						// The mobile top bar (`TopBar`): 3 rem, like the others.
						<header className="flex h-12 min-w-0 shrink-0 items-center gap-1 border-b px-2">
							<Icon icon="lucide:layers" className="mx-1 size-5 shrink-0 text-primary" />
							<DeckName className="ml-0 h-10 w-auto min-w-0 flex-1 px-1.5 text-sm font-semibold dark:bg-transparent" />
							<span className="flex size-10 shrink-0 items-center justify-center">
								<SaveIndicator compact />
							</span>
							{horizontal && <DeckTabs value={subtab} onChange={setSubtab} inHeader />}
						</header>
					)}
					<main ref={mainRef} className="min-h-0 min-w-0 flex-1">
						{view === "deck" ? (
							<div className="flex h-full min-h-0 flex-col">
								{!horizontal && <DeckTabs value={subtab} onChange={setSubtab} />}
								<div className="min-h-0 flex-1">
									{subtab === "list" ? leftPanel : subtab === "sheets" ? centered : rightPanel}
								</div>
							</div>
						) : view === "design" ? (
							design
						) : view === "table" ? (
							table
						) : view === "search" ? (
							searchRef
						) : (
							library
						)}
					</main>
				</div>
				{!tableFullscreen && (
					<MobileBottomBar
						view={view}
						onChange={changeView}
						onMore={() => setMoreOpen(true)}
						mostOpen={more}
						side={horizontal}
					/>
				)}
				<MoreSheet
					isOpen={more}
					onClose={() => setMoreOpen(false)}
					onSettings={() => setSettingsOpen(true)}
					view={view}
				/>
				<FpsCounter floating />
				{screenSize}
			</div>
		);
	}

	return (
		<div className={rootClasses}>
			<header
				className={cn(
					"flex h-12 shrink-0 items-center gap-2.5 border-b px-3 [[data-touch]_&]:h-14",
					tablet && "gap-1.5 px-2",
				)}
			>
				<div className="flex items-center gap-2">
					<Logo />
					<div className={cn("leading-tight", tablet && "hidden")}>
						<div className="text-sm font-semibold">Tapete</div>
						<div className="hidden text-[10px] text-muted-foreground lg:block">
							{t("A place for every player")}
						</div>
					</div>
				</div>
				<ToggleGroup
					type="single"
					size="sm"
					data-tabs=""
					data-tutorial="tabs"
					className={cn("ml-4 shrink-0", tablet && "ml-1")}
					value={view}
					onValueChange={(v) =>
						(v === "deck" ||
							v === "design" ||
							v === "library" ||
							v === "search" ||
							v === "table") &&
						changeView(v)
					}
				>
					<ToggleGroupItem
						value="table"
						className={cn("gap-1.5 px-3 text-xs", tablet && "px-2")}
						aria-label={t("Play")}
					>
						<Icon icon="game-icons:crossed-swords" className="size-3.5" />
						<span className="max-[860px]:hidden">{t("Play")}</span>
					</ToggleGroupItem>
					<ToggleGroupItem
						value="library"
						className={cn("gap-1.5 px-3 text-xs", tablet && "px-2")}
						aria-label={t("Library")}
					>
						<Icon icon="lucide:book-open" className="size-3.5" />
						<span className="max-[860px]:hidden">{t("Library")}</span>
					</ToggleGroupItem>
					<ToggleGroupItem
						value="deck"
						className={cn("gap-1.5 px-3 text-xs", tablet && "px-2")}
						aria-label={t("Deck")}
					>
						<Icon icon="lucide:layers" className="size-3.5" />
						<span className="max-[860px]:hidden">{t("Deck")}</span>
					</ToggleGroupItem>
					<ToggleGroupItem
						value="design"
						className={cn("gap-1.5 px-3 text-xs", tablet && "px-2")}
						aria-label={t("Design")}
					>
						<Icon icon="lucide:brush" className="size-3.5" />
						<span className="max-[860px]:hidden">{t("Design")}</span>
					</ToggleGroupItem>
					<ToggleGroupItem
						value="search"
						className={cn("gap-1.5 px-3 text-xs", tablet && "px-2")}
						aria-label={t("Search")}
					>
						<Icon icon="lucide:search" className="size-3.5" />
						<span className="max-[860px]:hidden">{t("Search")}</span>
					</ToggleGroupItem>
				</ToggleGroup>
				{view !== "library" && view !== "search" && view !== "table" && <DeckName />}
				<div className={cn("ml-auto flex items-center gap-2.5", tablet && "gap-1.5")}>
					{view === "deck" && (
						<div className="flex items-center">
							<FoldButton
								panel={leftRef}
								folded={leftFolded}
								side="left"
								show={t("Show the card list")}
								hide={t("Hide the card list")}
							/>
							{!tablet && (
								<FoldButton
									panel={rightRef}
									folded={rightFolded}
									side="right"
									show={t("Show the export panel")}
									hide={t("Hide the export panel")}
								/>
							)}
						</div>
					)}
					<FpsCounter />
					<SaveIndicator />
					<UpdateButton />
					{tablet && view === "deck" && (
						<Button
							size="sm"
							variant="outline"
							data-tutorial="export-button"
							onClick={() => setExportOpen(true)}
						>
							<Icon icon="lucide:printer" className="size-4" />
							{t("Export")}
						</Button>
					)}
					<FriendsButton />
					<WithTooltip content={t("Tutorial for this screen")}>
						<Button
							size="icon-sm"
							variant="ghost"
							data-tutorial="help"
							onClick={() => useUi.getState().openTutorial(view)}
							aria-label={t("Tutorial for this screen")}
						>
							<Icon icon="lucide:circle-help" className="size-4" />
						</Button>
					</WithTooltip>
					{/* With the window narrow, only the icon: the tooltip says what it is. */}
					<WithTooltip content={settingsNotice ?? t("Settings")}>
						<Button
							size="sm"
							variant="ghost"
							data-tutorial="settings"
							onClick={() => setSettingsOpen(true)}
							aria-label={settingsNotice ? `${t("Settings")}: ${settingsNotice}` : t("Settings")}
							className="relative"
						>
							<Icon icon="lucide:settings" className="size-4" />
							<span className="hidden lg:inline">{t("Settings")}</span>
							<UpdateDot />
						</Button>
					</WithTooltip>
					{/* Only in full screen: the system hides its buttons. */}
					<WindowControls />
				</div>
			</header>

			<main ref={mainRef} className="min-h-0 flex-1">
				{view === "deck" ? (
					tablet ? (
						<ResizablePanelGroup
							orientation="horizontal"
							defaultLayout={tabletLayout.defaultLayout}
							onLayoutChanged={tabletLayout.onLayoutChanged}
						>
							<ResizablePanel
								id="left"
								defaultSize="38"
								minSize={260}
								collapsible
								panelRef={leftRef}
								onResize={() => setLeftFolded(leftRef.current?.isCollapsed() ?? false)}
							>
								{leftPanel}
							</ResizablePanel>
							<ResizeHandle withHandle />
							<ResizablePanel id="center" minSize={360}>
								{centered}
							</ResizablePanel>
						</ResizablePanelGroup>
					) : (
						<ResizablePanelGroup
							orientation="horizontal"
							defaultLayout={layout.defaultLayout}
							onLayoutChanged={layout.onLayoutChanged}
						>
							<ResizablePanel
								id="left"
								defaultSize="22"
								minSize={260}
								collapsible
								panelRef={leftRef}
								onResize={() => setLeftFolded(leftRef.current?.isCollapsed() ?? false)}
							>
								{leftPanel}
							</ResizablePanel>
							<ResizeHandle withHandle />
							<ResizablePanel id="center" minSize={360}>
								{centered}
							</ResizablePanel>
							<ResizeHandle withHandle />
							<ResizablePanel
								id="right"
								defaultSize="22"
								minSize={260}
								collapsible
								panelRef={rightRef}
								onResize={() => setRightFolded(rightRef.current?.isCollapsed() ?? false)}
							>
								{rightPanel}
							</ResizablePanel>
						</ResizablePanelGroup>
					)
				) : view === "design" ? (
					design
				) : view === "table" ? (
					table
				) : view === "search" ? (
					searchRef
				) : (
					library
				)}
			</main>

			{/* Tablet: Export slides out from one side, with its button on the bar. */}
			{tablet && (
				<Dialog open={exportDeck && view === "deck"} onOpenChange={setExportOpen}>
					<Sheet
						side="right"
						unsavedChanges={false}
						aria-describedby={undefined}
						className="gap-0 p-0 pt-[env(safe-area-inset-top)]"
					>
						<DialogTitle className="sr-only">{t("Export")}</DialogTitle>
						<div className="min-h-0 flex-1">{rightPanel}</div>
					</Sheet>
				</Dialog>
			)}
			{screenSize}
		</div>
	);
}

/** Folds or unfolds one of the side panels of Deck. */
function FoldButton({
	panel,
	folded,
	side,
	show,
	hide,
}: {
	panel: RefObject<PanelImperativeHandle | null>;
	folded: boolean;
	side: "left" | "right";
	show: string;
	hide: string;
}) {
	const label = folded ? show : hide;
	const icon =
		side === "left"
			? folded
				? "lucide:panel-left-open"
				: "lucide:panel-left-close"
			: folded
				? "lucide:panel-right-open"
				: "lucide:panel-right-close";
	return (
		<WithTooltip content={label}>
			<Button
				size="icon-sm"
				variant="ghost"
				aria-label={label}
				aria-pressed={!folded}
				onClick={() => (folded ? panel.current?.expand() : panel.current?.collapse())}
			>
				<Icon icon={icon} className="size-4" />
			</Button>
		</WithTooltip>
	);
}

/** The open deck's name, editable in the bar (saved with the deck). */
function DeckName({ className }: { className?: string }) {
	const { t } = useLang();
	const saved = useDeck((s) => s.deck?.name ?? "");
	// The factory one, in the current language (`lib/deck-name.ts`): if left untouched, what is
	// stored does not change.
	const name = useDeckName()(saved);
	const [text, setText] = useState(name);
	useEffect(() => setText(name), [name]);
	const confirm = () => {
		const clean = text.trim();
		if (!clean) return setText(name);
		if (clean !== name) useDeck.getState().setWithoutHistory({ name: clean });
	};
	// When going to the background (Android) the field does not lose focus and its text would be
	// lost: it is committed before `lib/lifecycle.ts` saves the deck (with `capture`, the first to
	// hear the `visibilitychange`).
	const onLeave = useRef(confirm);
	onLeave.current = confirm;
	useEffect(() => {
		const f = () => {
			if (document.visibilityState === "hidden") onLeave.current();
		};
		document.addEventListener("visibilitychange", f, { capture: true });
		return () => document.removeEventListener("visibilitychange", f, { capture: true });
	}, []);
	return (
		<Input
			value={text}
			onChange={(e) => setText(e.target.value)}
			onBlur={confirm}
			onKeyDown={(e) => {
				if (e.key === "Enter") (e.target as HTMLInputElement).blur();
				if (e.key === "Escape") setText(name);
			}}
			aria-label={t("Deck name")}
			data-tutorial="deck-name"
			className={cn(
				"ml-2 h-7 w-64 min-w-24 shrink border-transparent bg-transparent text-sm font-medium shadow-none hover:border-input focus-visible:border-input",
				className,
			)}
		/>
	);
}
