import { useEffect, useState } from "react";
import { useDefaultLayout } from "react-resizable-panels";
import { toast } from "sonner";
import type { CacheStats } from "@/bindings/CacheStats";
import type { ImagePolicy } from "@/bindings/ImagePolicy";
import type { ParsedDecklist } from "@/bindings/ParsedDecklist";
import { ConfirmDialog } from "@/components/confirm";
import { FieldSection, Row, SelectField, type SelectOption, SwitchRow } from "@/components/fields";
import { Icon } from "@/components/icon";
import { useLang } from "@/components/language-provider";
import { MenuButton, MenuRow } from "@/components/menu-sheet";
import { ResizeHandle } from "@/components/resize-handle";
import { TopBar } from "@/components/top-bar";
import { Button } from "@/components/ui/button";
import { Checkbox } from "@/components/ui/checkbox";
import { Input } from "@/components/ui/input";
import { Progress } from "@/components/ui/progress";
import { ResizablePanel, ResizablePanelGroup } from "@/components/ui/resizable";
import { ScrollArea } from "@/components/ui/scroll-area";
import { WithTooltip } from "@/components/ui/with-tooltip";
import { WithHelp } from "@/components/with-help";
import { ownDataOf } from "@/features/design/groups";
import { ExperimentalRows } from "@/features/own-card/experimental-rows";
import { GameListRows } from "@/features/table/lists/game-lists";
import { blurryCards } from "@/lib/cards";
import { useFormFactor } from "@/lib/form-factor";
import type { ThumbnailWidth } from "@/lib/image-url";
import { call } from "@/lib/ipc";
import { SCRYFALL_LANGUAGES } from "@/lib/languages";
import { useDeck } from "@/stores/deck-store";
import { useExperimental } from "@/stores/experimental-store";
import { useJob } from "@/stores/job-store";
import { usePlan } from "@/stores/plan-store";
import { useUi } from "@/stores/ui-store";
import {
	cancelJob,
	genericCardBack,
	loadList,
	reapplyLanguage,
	sharpenImages,
	uploadCardBack,
	uploadCustomCards,
} from "./actions";
import { EXAMPLE } from "./example";
import { ListEditor } from "./list-editor";

/** Scryfall languages, with their own names (not translated). */
const LANGUAGES: SelectOption<string>[] = SCRYFALL_LANGUAGES.map((i) => ({
	value: i.code,
	label: i.native,
}));

function formatMegabytes(b: number) {
	return `${(b / 1024 / 1024).toFixed(b > 100 * 1024 * 1024 ? 0 : 1)} MB`;
}

/**
 * **Left panel**: the card list and everything that puts cards into the deck (load, add, import,
 * upload custom images).
 */
export function DecklistPanel() {
	const { t, message } = useLang();
	const text = useDeck((s) => s.deck?.decklistText ?? "");
	const blurry = useDeck((s) => blurryCards(s.deck?.cards ?? []).length);
	const hasCards = useDeck((s) => (s.deck?.cards.length ?? 0) > 0);
	const experimental = useExperimental();
	const hasOwn = useDeck((s) => s.deck?.cards.some((c) => ownDataOf(c) !== null) ?? false);
	const setWithoutHistory = useDeck((s) => s.setWithoutHistory);
	const deckId = useDeck((s) => s.deck?.id ?? null);
	// The game lists are read again each time the deck has been saved: how many cards count may
	// have changed (a list is checked against what is in the database).
	const savedVersion = useDeck((s) => (s.saved === "saved" ? s.version : null));
	const [listsKey, setListsKey] = useState(0);
	useEffect(() => {
		if (savedVersion !== null) setListsKey(savedVersion);
	}, [savedVersion]);
	const job = useJob((s) => s.current);
	const busy = job !== null;
	const ui = useUi();
	const mobile = useFormFactor().size === "phone";
	const [parsed, setParsed] = useState<ParsedDecklist | null>(null);
	const [confirmLoad, setConfirmLoad] = useState(false);
	const [dontAsk, setDontAsk] = useState(false);
	const [cacheToClear, setCacheToClear] = useState<CacheStats | null>(null);
	const [url, setUrl] = useState("");
	const [withSideboard, setWithSideboard] = useState(false);
	const [importing, setImporting] = useState(false);
	const layout = useDefaultLayout({ id: "tapete.panel-lista", storage: localStorage });

	const guarded = (f: () => Promise<unknown>) => async () => {
		try {
			const notice = await f();
			if (typeof notice === "string") toast.warning(notice);
		} catch (e) {
			toast.error(message(e));
		}
	};

	const load = guarded(() => loadList(text, "replace", t));
	const pressLoad = () => {
		if (hasCards && ui.confirmOnLoad) setConfirmLoad(true);
		else void load();
	};

	const importDeck = guarded(async () => {
		setImporting(true);
		try {
			const r = await call("import_archidekt", {
				url: url.trim(),
				includeSideboard: withSideboard,
			});
			setWithoutHistory({ decklistText: r.text });
			useUi
				.getState()
				.announce(t("List imported from Archidekt ({n} cards)", { n: r.list.cardCount }));
			setUrl("");
		} finally {
			setImporting(false);
		}
	});

	const askClearCache = guarded(async () => {
		setCacheToClear(await call("cache_stats", {}));
	});

	const policies: SelectOption<ImagePolicy>[] = [
		{ value: "withImage", label: t("With image") },
		{ value: "bestAvailable", label: t("Best available") },
		{ value: "highresOnly", label: t("High resolution only") },
	];
	const qualities: SelectOption<string>[] = [
		{ value: "244", label: t("Low (244 px)") },
		{ value: "488", label: t("Normal (488 px)") },
		{ value: "672", label: t("High (672 px)") },
		{ value: "745", label: t("Maximum (745 px)") },
	];

	const dialogs = (
		<>
			<ConfirmDialog
				isOpen={confirmLoad}
				onClose={() => setConfirmLoad(false)}
				title={t("Replace the deck's cards?")}
				description={t(
					"The current cards are replaced by the ones in the list. You can undo with Ctrl+Z.",
				)}
				action={t("Replace")}
				onConfirm={() => {
					if (dontAsk) ui.setPreference("confirmOnLoad", false);
					void load();
				}}
			>
				<label className="flex items-center gap-2 text-xs">
					<Checkbox checked={dontAsk} onCheckedChange={(v) => setDontAsk(v === true)} />
					{t("Don't ask again")}
				</label>
			</ConfirmDialog>

			<ConfirmDialog
				isOpen={cacheToClear !== null}
				onClose={() => setCacheToClear(null)}
				title={t("Clear the thumbnail cache?")}
				description={t(
					"It takes {mb} in {n} files. They're regenerated when viewed. Your decks' images aren't touched.",
					{ mb: formatMegabytes(cacheToClear?.bytes ?? 0), n: cacheToClear?.files ?? 0 },
				)}
				action={t("Clear")}
				onConfirm={guarded(async () => {
					const r = await call("cache_clear", {});
					useUi.getState().announce(t("Cache cleared ({mb})", { mb: formatMegabytes(r.bytes) }));
				})}
			/>
		</>
	);

	const listButtons = (
		<>
			<WithTooltip content={t("Browse a whole set and pick cards")}>
				<Button
					size="xs"
					variant="ghost"
					onClick={() => useUi.getState().open({ kind: "sets" })}
					disabled={busy}
				>
					<Icon icon="lucide:grid-3x3" />
					{t("Sets")}
				</Button>
			</WithTooltip>
			<WithTooltip content={t("Insert an example list")}>
				<Button
					size="xs"
					variant="ghost"
					onClick={() => setWithoutHistory({ decklistText: EXAMPLE })}
					disabled={busy}
				>
					<Icon icon="lucide:file-text" />
					{t("Example")}
				</Button>
			</WithTooltip>
			<WithTooltip content={t("Empty the box (the deck's cards aren't touched)")}>
				<Button
					size="xs"
					variant="ghost"
					onClick={() => setWithoutHistory({ decklistText: "" })}
					disabled={busy || text === ""}
				>
					<Icon icon="lucide:eraser" />
					{t("Clear")}
				</Button>
			</WithTooltip>
		</>
	);
	const editor = (
		<ListEditor
			value={text}
			onChange={(v) => setWithoutHistory({ decklistText: v })}
			onRead={setParsed}
			disabled={busy}
		/>
	);
	const loadBlock = (
		<>
			<div className="flex items-center justify-between text-[11px] text-muted-foreground">
				<span>{parsed ? t("{n} cards in the list", { n: parsed.cardCount }) : " "}</span>
				{parsed && parsed.invalidCount > 0 && (
					<span className="text-destructive">
						{t("{n} lines not understood", { n: parsed.invalidCount })}
					</span>
				)}
			</div>
			<div className="grid grid-cols-[1fr_auto] gap-1.5">
				<Button size="sm" onClick={pressLoad} disabled={busy || !parsed?.cardCount}>
					<Icon icon="lucide:download" />
					{t("Load list")}
				</Button>
				<WithTooltip content={t("Add these cards to the end of the deck")}>
					<Button
						size="sm"
						variant="outline"
						onClick={guarded(() => loadList(text, "add", t))}
						disabled={busy || !parsed?.cardCount}
					>
						<Icon icon="lucide:plus" />
						{t("Add")}
					</Button>
				</WithTooltip>
			</div>
			<div className="flex items-center justify-between gap-2">
				<label className="flex items-center gap-2 text-xs">
					<Checkbox
						checked={ui.addTokens}
						onCheckedChange={(v) => ui.setPreference("addTokens", v === true)}
					/>
					{t("Add tokens automatically")}
				</label>
				<WithHelp
					content={t(
						"Finds the tokens that the cards in the loaded deck create (linked custom cards too) and lets you pick which to add.",
					)}
				>
					<Button
						size="xs"
						variant="ghost"
						onClick={() => useUi.getState().open({ kind: "tokens" })}
						disabled={busy || !hasCards}
					>
						<Icon icon="lucide:coins" />
						{t("Detect tokens")}
					</Button>
				</WithHelp>
			</div>
		</>
	);
	const sections = (
		<>
			<FieldSection
				id="importar"
				title={t("Import from URL")}
				icon={<Icon icon="lucide:link" className="size-3.5" />}
			>
				<div className="flex gap-1.5">
					<Input
						value={url}
						onChange={(e) => setUrl(e.target.value)}
						placeholder="https://archidekt.com/decks/…"
						className="h-7 text-xs [[data-touch]_&]:h-11"
						data-filter=""
						onKeyDown={(e) => e.key === "Enter" && url.trim() && void importDeck()}
					/>
					<Button
						size="sm"
						variant="outline"
						className="h-7 [[data-touch]_&]:h-11"
						disabled={!url.trim() || importing}
						onClick={importDeck}
					>
						{importing ? (
							<Icon icon="lucide:loader-2" className="animate-spin" />
						) : (
							<Icon icon="lucide:list-plus" />
						)}
						{t("Import")}
					</Button>
				</div>
				<label className="flex items-center gap-2 text-xs">
					<Checkbox checked={withSideboard} onCheckedChange={(v) => setWithSideboard(v === true)} />
					{t("Include the sideboard")}
				</label>
				<p className="text-[11px] text-muted-foreground">
					{t("Archidekt. Moxfield isn't possible: copy the list and paste it above.")}
				</p>
			</FieldSection>

			<FieldSection
				id="propias"
				title={t("Custom images")}
				icon={<Icon icon="lucide:image-plus" className="size-3.5" />}
			>
				<div className="grid grid-cols-2 gap-1.5">
					<Button size="sm" variant="outline" onClick={guarded(() => uploadCustomCards(t))}>
						<Icon icon="lucide:upload" />
						{t("Upload cards")}
					</Button>
					<Button size="sm" variant="outline" onClick={guarded(() => uploadCardBack(t))}>
						<Icon icon="lucide:square-stack" />
						{t("Upload back")}
					</Button>
				</div>
				<Button size="xs" variant="ghost" onClick={guarded(() => genericCardBack(t))}>
					<Icon icon="lucide:refresh-cw" />
					{t("Back to the generic card back")}
				</Button>
				<div className="flex flex-col gap-1.5">
					<WithHelp
						className="[[data-touch]_&]:[&>button:first-child]:flex-1"
						content={t(
							"Looks up the real Scryfall card for each custom image (by file name or by reading the card: the title, the original name at the bottom or any line) and shows you what it found so you can review it before linking. With several cards selected, only those to begin with.",
						)}
					>
						<Button
							size="sm"
							variant="outline"
							onClick={() => {
								const sel = useUi.getState().selection;
								// A single selected card is usually left over from an earlier click (duplicate, the
								// menu…): by default, the whole deck; the dialog lets you choose.
								useUi.getState().open({
									kind: "batchLink",
									ids: sel.length > 0 ? sel : undefined,
									selectionOnly: sel.length > 1,
								});
							}}
							disabled={busy}
						>
							<Icon icon="lucide:link-2" />
							{t("Link to a card")}
						</Button>
					</WithHelp>
				</div>
				<p className="text-[11px] text-muted-foreground">
					{t(
						"You can also drag images onto the preview: on a card they replace it; elsewhere, they're added.",
					)}
				</p>
			</FieldSection>

			{deckId && (experimental || hasOwn) && (
				<FieldSection
					id="experimentales"
					title={t("Experimental cards")}
					icon={<Icon icon="game-icons:erlenmeyer" className="size-3.5" />}
				>
					<ExperimentalRows deckId={deckId} refreshKey={listsKey} />
				</FieldSection>
			)}

			{deckId && (
				<FieldSection
					id="listas-juego"
					title={t("Game lists")}
					icon={<Icon icon="lucide:list-checks" className="size-3.5" />}
				>
					<GameListRows deckId={deckId} refreshKey={listsKey} />
				</FieldSection>
			)}

			<FieldSection
				id="opciones"
				title={t("Options")}
				icon={<Icon icon="lucide:languages" className="size-3.5" />}
			>
				<Row label={t("Card language")}>
					<SelectField
						value={ui.lang}
						options={LANGUAGES}
						onChange={(v) => ui.setPreference("lang", v)}
						ariaLabel={t("Card language")}
					/>
				</Row>
				<Row
					label={t("Images")}
					help={t("Which printing is chosen when the list doesn't name the set")}
				>
					<SelectField
						value={ui.imagePolicy}
						options={policies}
						onChange={(v) => ui.setPreference("imagePolicy", v)}
						ariaLabel={t("Images")}
					/>
				</Row>
				<Row
					label={t("Preview quality")}
					help={t("Screen only. The PDF always uses the export resolution.")}
				>
					<SelectField
						value={String(ui.previewQuality)}
						options={qualities}
						onChange={(v) => ui.setPreference("previewQuality", Number(v) as ThumbnailWidth)}
						ariaLabel={t("Preview quality")}
					/>
				</Row>
				<SwitchRow
					label={t("Ask before replacing the cards")}
					value={ui.confirmOnLoad}
					onChange={(v) => ui.setPreference("confirmOnLoad", v)}
				/>
				<WithHelp
					className="[[data-touch]_&]:[&>button:first-child]:flex-1"
					content={t("Fetches the unlocked cards again in the chosen language")}
				>
					<Button
						size="sm"
						variant="outline"
						onClick={guarded(() => reapplyLanguage(t))}
						disabled={busy || !hasCards}
					>
						<Icon icon="lucide:languages" />
						{t("Reapply language")}
					</Button>
				</WithHelp>
				{blurry > 0 && (
					<WithHelp
						className="[[data-touch]_&]:[&>button:first-child]:flex-1"
						content={t(
							"Scryfall only has a small scan of these cards: the sharp image of the same printing is looked for in Gatherer, the catalogue of Wizards",
						)}
					>
						<Button
							size="sm"
							variant="outline"
							onClick={guarded(() => sharpenImages(t))}
							disabled={busy}
						>
							<Icon icon="ph:sparkle" />
							{t("Sharpen blurry images")} ({blurry})
						</Button>
					</WithHelp>
				)}
				<Button size="xs" variant="ghost" onClick={askClearCache}>
					<Icon icon="lucide:trash-2" />
					{t("Clear thumbnail cache")}
				</Button>
			</FieldSection>
		</>
	);

	if (mobile)
		return (
			<section className="flex h-full min-h-0 flex-col [&_[data-slot=button]]:text-xs [&_button[data-slot=tooltip-trigger]]:text-xs">
				{/* Mobile: the usual top bar and, below it, everything in a single scrolling column
				    (without the handle: with a finger the height is not split). */}
				<TopBar
					title={t("Decklist")}
					className="landscape:[[data-form-factor=phone][data-keyboard]_&]:hidden"
				>
					<Button
						size="icon-sm"
						variant="ghost"
						onClick={() => useUi.getState().open({ kind: "sets" })}
						disabled={busy}
						aria-label={t("Browse a whole set and pick cards")}
					>
						<Icon icon="lucide:grid-3x3" />
					</Button>
					<MenuButton label={t("More actions")} title={t("Decklist")}>
						<MenuRow
							icon="lucide:file-text"
							text={t("Insert an example list")}
							onClick={() => setWithoutHistory({ decklistText: EXAMPLE })}
							disabled={busy}
						/>
						<MenuRow
							icon="lucide:eraser"
							text={t("Empty the box (the deck's cards aren't touched)")}
							onClick={() => setWithoutHistory({ decklistText: "" })}
							disabled={busy || text === ""}
						/>
					</MenuButton>
				</TopBar>
				<ScrollArea className="min-h-0 flex-1">
					<div className="flex flex-col gap-2.5 p-2.5">
						<div className="flex h-[38dvh] min-h-40 flex-col" data-tutorial="list-box">
							{editor}
						</div>
						<div className="flex flex-col gap-2.5" data-tutorial="list-options">
							{loadBlock}
						</div>
						{sections}
					</div>
				</ScrollArea>
				<PanelFooter />
				{dialogs}
			</section>
		);

	return (
		<section className="flex h-full min-h-0 flex-col [&_[data-slot=button]]:text-xs [&_button[data-slot=tooltip-trigger]]:text-xs">
			<div className="flex items-center gap-1.5 px-2.5 pt-2.5">
				<h2 className="flex-1 text-[11px] font-semibold uppercase tracking-widest text-muted-foreground">
					{t("Decklist")}
				</h2>
				{listButtons}
			</div>

			{/* The list box and what is below it, with a handle in between to give the box whatever
			    height you want (it is remembered). */}
			<ResizablePanelGroup
				orientation="vertical"
				className="min-h-0 flex-1"
				defaultLayout={layout.defaultLayout}
				onLayoutChanged={layout.onLayoutChanged}
			>
				<ResizablePanel id="list" defaultSize="45" minSize={72}>
					<div className="flex h-full min-h-0 flex-col p-2.5 pb-1.5" data-tutorial="list-box">
						{editor}
					</div>
				</ResizablePanel>
				<ResizeHandle withHandle />
				<ResizablePanel id="options" minSize={160}>
					<div className="flex h-full min-h-0 flex-col" data-tutorial="list-options">
						<div className="flex shrink-0 flex-col gap-2.5 p-2.5">{loadBlock}</div>

						<ScrollArea className="min-h-0 flex-1 border-t">
							<div className="flex flex-col gap-2.5 p-2.5">{sections}</div>
						</ScrollArea>
					</div>
				</ResizablePanel>
			</ResizablePanelGroup>

			<PanelFooter />
			{dialogs}
		</section>
	);
}

/** The footer: the running job (with “Cancel”) or the summary and the last action. */
function PanelFooter() {
	const { t } = useLang();
	const job = useJob((s) => s.current);
	const cards = useDeck((s) => s.deck?.cards.length ?? 0);
	const markedCount = useDeck((s) => s.deck?.cards.filter((c) => c.mark).length ?? 0);
	const sheets = usePlan((s) => s.plan?.sheets ?? 0);
	const latest = useUi((s) => s.lastAction);
	const [visible, setVisible] = useState(latest);

	useEffect(() => {
		setVisible(latest);
		if (!latest) return;
		const id = setTimeout(() => useUi.getState().announce(null), 8000);
		return () => clearTimeout(id);
	}, [latest]);

	return (
		<footer className="flex min-h-11 shrink-0 flex-col justify-center gap-1 border-t px-2.5 py-1.5 text-[11px] landscape:[[data-form-factor=phone][data-keyboard]_&]:hidden">
			{job ? (
				<>
					<div className="flex items-center gap-2">
						<Icon icon="lucide:loader-2" className="size-3.5 animate-spin text-primary" />
						<span className="flex-1 truncate">{job.phase}</span>
						{job.total > 0 && (
							<span className="font-mono text-muted-foreground">
								{job.doneCount}/{job.total}
							</span>
						)}
						<Button size="xs" variant="ghost" onClick={cancelJob} disabled={!job.jobId}>
							<Icon icon="lucide:x" />
							{t("Cancel")}
						</Button>
					</div>
					<Progress value={job.total ? (job.doneCount / job.total) * 100 : 0} className="h-1" />
				</>
			) : (
				<div className="flex items-center gap-2">
					<span className="font-medium">
						{t("{n} cards · {p} sheets", { n: cards, p: sheets })}
						{markedCount > 0 && (
							<WithHelp
								content={t(
									"Marked as design variant, optional, sideboard or copy: they are printed, but do not count for the deck.",
								)}
							>
								<span className="text-muted-foreground">
									{" "}
									· {t("{n} marked", { n: markedCount })}
								</span>
							</WithHelp>
						)}
					</span>
					{visible && (
						<span className="min-w-0 flex-1 truncate text-right text-muted-foreground">
							{visible}
						</span>
					)}
				</div>
			)}
		</footer>
	);
}
