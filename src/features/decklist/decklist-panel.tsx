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
import { useFormFactor } from "@/lib/form-factor";
import type { ThumbnailWidth } from "@/lib/image-url";
import { call } from "@/lib/ipc";
import { SCRYFALL_LANGUAGES } from "@/lib/languages";
import { useDeck } from "@/stores/deck-store";
import { useJob } from "@/stores/job-store";
import { usePlan } from "@/stores/plan-store";
import { useUi } from "@/stores/ui-store";
import {
	cancelJob,
	genericCardBack,
	loadList,
	reapplyLanguage,
	uploadCardBack,
	uploadCustomCards,
} from "./actions";
import { EXAMPLE } from "./example";
import { ListEditor } from "./list-editor";

/** Scryfall languages, with their own names (not translated). */
const LANGUAGES: SelectOption<string>[] = SCRYFALL_LANGUAGES.map((i) => ({
	valor: i.codigo,
	etiqueta: i.nativo,
}));

function formatMegabytes(b: number) {
	return `${(b / 1024 / 1024).toFixed(b > 100 * 1024 * 1024 ? 0 : 1)} MB`;
}

/**
 * **Left panel**: the card list and everything that puts cards into the deck (load, add, import,
 * upload custom images).
 */
export function DecklistPanel() {
	const { t, mensaje: message } = useLang();
	const text = useDeck((s) => s.deck?.decklistText ?? "");
	const hasCards = useDeck((s) => (s.deck?.cards.length ?? 0) > 0);
	const setWithoutHistory = useDeck((s) => s.setSinHistorial);
	const job = useJob((s) => s.actual);
	const busy = job !== null;
	const ui = useUi();
	const mobile = useFormFactor().tamano === "movil";
	const [parsed, setParsed] = useState<ParsedDecklist | null>(null);
	const [confirmLoad, setConfirmLoad] = useState(false);
	const [dontAsk, setDontAsk] = useState(false);
	const [cacheToClear, setCacheToClear] = useState<CacheStats | null>(null);
	const [url, setUrl] = useState("");
	const [withSideboard, setWithSideboard] = useState(false);
	const [importing, setImporting] = useState(false);
	const layout = useDefaultLayout({ id: "proxybuilder.panel-lista", storage: localStorage });

	const guarded = (f: () => Promise<unknown>) => async () => {
		try {
			const notice = await f();
			if (typeof notice === "string") toast.warning(notice);
		} catch (e) {
			toast.error(message(e));
		}
	};

	const load = guarded(() => loadList(text, "reemplazar", t));
	const pressLoad = () => {
		if (hasCards && ui.pedirConfirmacionAlCargar) setConfirmLoad(true);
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
				.anunciar(t("List imported from Archidekt ({n} cards)", { n: r.list.cardCount }));
			setUrl("");
		} finally {
			setImporting(false);
		}
	});

	const askClearCache = guarded(async () => {
		setCacheToClear(await call("cache_stats", {}));
	});

	const policies: SelectOption<ImagePolicy>[] = [
		{ valor: "withImage", etiqueta: t("With image") },
		{ valor: "bestAvailable", etiqueta: t("Best available") },
		{ valor: "highresOnly", etiqueta: t("High resolution only") },
	];
	const qualities: SelectOption<string>[] = [
		{ valor: "244", etiqueta: t("Low (244 px)") },
		{ valor: "488", etiqueta: t("Normal (488 px)") },
		{ valor: "672", etiqueta: t("High (672 px)") },
		{ valor: "745", etiqueta: t("Maximum (745 px)") },
	];

	const dialogs = (
		<>
			<ConfirmDialog
				abierto={confirmLoad}
				onCerrar={() => setConfirmLoad(false)}
				titulo={t("Replace the deck's cards?")}
				descripcion={t(
					"The current cards are replaced by the ones in the list. You can undo with Ctrl+Z.",
				)}
				accion={t("Replace")}
				onConfirmar={() => {
					if (dontAsk) ui.setPreferencia("pedirConfirmacionAlCargar", false);
					void load();
				}}
			>
				<label className="flex items-center gap-2 text-xs">
					<Checkbox checked={dontAsk} onCheckedChange={(v) => setDontAsk(v === true)} />
					{t("Don't ask again")}
				</label>
			</ConfirmDialog>

			<ConfirmDialog
				abierto={cacheToClear !== null}
				onCerrar={() => setCacheToClear(null)}
				titulo={t("Clear the thumbnail cache?")}
				descripcion={t(
					"It takes {mb} in {n} files. They're regenerated when viewed. Your decks' images aren't touched.",
					{ mb: formatMegabytes(cacheToClear?.bytes ?? 0), n: cacheToClear?.files ?? 0 },
				)}
				accion={t("Clear")}
				onConfirmar={guarded(async () => {
					const r = await call("cache_clear", {});
					useUi.getState().anunciar(t("Cache cleared ({mb})", { mb: formatMegabytes(r.bytes) }));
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
					onClick={() => useUi.getState().abrir({ tipo: "sets" })}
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
			valor={text}
			onChange={(v) => setWithoutHistory({ decklistText: v })}
			onLeida={setParsed}
			deshabilitado={busy}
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
						onClick={guarded(() => loadList(text, "anadir", t))}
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
						onCheckedChange={(v) => ui.setPreferencia("addTokens", v === true)}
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
						onClick={() => useUi.getState().abrir({ tipo: "fichas" })}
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
				titulo={t("Import from URL")}
				icono={<Icon icon="lucide:link" className="size-3.5" />}
			>
				<div className="flex gap-1.5">
					<Input
						value={url}
						onChange={(e) => setUrl(e.target.value)}
						placeholder="https://archidekt.com/decks/…"
						className="h-7 text-xs [[data-tactil]_&]:h-11"
						data-filtro=""
						onKeyDown={(e) => e.key === "Enter" && url.trim() && void importDeck()}
					/>
					<Button
						size="sm"
						variant="outline"
						className="h-7 [[data-tactil]_&]:h-11"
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
				titulo={t("Custom images")}
				icono={<Icon icon="lucide:image-plus" className="size-3.5" />}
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
						className="[[data-tactil]_&]:[&>button:first-child]:flex-1"
						content={t(
							"Looks up the real Scryfall card for each custom image (by file name or by reading the card: the title, the original name at the bottom or any line) and shows you what it found so you can review it before linking. With several cards selected, only those to begin with.",
						)}
					>
						<Button
							size="sm"
							variant="outline"
							onClick={() => {
								const sel = useUi.getState().seleccion;
								// A single selected card is usually left over from an earlier click (duplicate, the
								// menu…): by default, the whole deck; the dialog lets you choose.
								useUi.getState().abrir({
									tipo: "vincularLote",
									ids: sel.length > 0 ? sel : undefined,
									soloSeleccion: sel.length > 1,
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

			<FieldSection
				id="opciones"
				titulo={t("Options")}
				icono={<Icon icon="lucide:languages" className="size-3.5" />}
			>
				<Row etiqueta={t("Card language")}>
					<SelectField
						valor={ui.lang}
						opciones={LANGUAGES}
						onChange={(v) => ui.setPreferencia("lang", v)}
						ariaLabel={t("Card language")}
					/>
				</Row>
				<Row
					etiqueta={t("Images")}
					ayuda={t("Which printing is chosen when the list doesn't name the set")}
				>
					<SelectField
						valor={ui.imagePolicy}
						opciones={policies}
						onChange={(v) => ui.setPreferencia("imagePolicy", v)}
						ariaLabel={t("Images")}
					/>
				</Row>
				<Row
					etiqueta={t("Preview quality")}
					ayuda={t("Screen only. The PDF always uses the export resolution.")}
				>
					<SelectField
						valor={String(ui.calidadVista)}
						opciones={qualities}
						onChange={(v) => ui.setPreferencia("calidadVista", Number(v) as ThumbnailWidth)}
						ariaLabel={t("Preview quality")}
					/>
				</Row>
				<SwitchRow
					etiqueta={t("Ask before replacing the cards")}
					valor={ui.pedirConfirmacionAlCargar}
					onChange={(v) => ui.setPreferencia("pedirConfirmacionAlCargar", v)}
				/>
				<WithHelp
					className="[[data-tactil]_&]:[&>button:first-child]:flex-1"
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
					titulo={t("Decklist")}
					className="landscape:[[data-formato=movil][data-teclado]_&]:hidden"
				>
					<Button
						size="icon-sm"
						variant="ghost"
						onClick={() => useUi.getState().abrir({ tipo: "sets" })}
						disabled={busy}
						aria-label={t("Browse a whole set and pick cards")}
					>
						<Icon icon="lucide:grid-3x3" />
					</Button>
					<MenuButton etiqueta={t("More actions")} titulo={t("Decklist")}>
						<MenuRow
							icono="lucide:file-text"
							texto={t("Insert an example list")}
							onClick={() => setWithoutHistory({ decklistText: EXAMPLE })}
							disabled={busy}
						/>
						<MenuRow
							icono="lucide:eraser"
							texto={t("Empty the box (the deck's cards aren't touched)")}
							onClick={() => setWithoutHistory({ decklistText: "" })}
							disabled={busy || text === ""}
						/>
					</MenuButton>
				</TopBar>
				<ScrollArea className="min-h-0 flex-1">
					<div className="flex flex-col gap-2.5 p-2.5">
						<div className="flex h-[38dvh] min-h-40 flex-col" data-tutorial="lista-cuadro">
							{editor}
						</div>
						<div className="flex flex-col gap-2.5" data-tutorial="lista-opciones">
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
				<ResizablePanel id="lista" defaultSize="45" minSize={72}>
					<div className="flex h-full min-h-0 flex-col p-2.5 pb-1.5" data-tutorial="lista-cuadro">
						{editor}
					</div>
				</ResizablePanel>
				<ResizeHandle withHandle />
				<ResizablePanel id="opciones" minSize={160}>
					<div className="flex h-full min-h-0 flex-col" data-tutorial="lista-opciones">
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
	const job = useJob((s) => s.actual);
	const cards = useDeck((s) => s.deck?.cards.length ?? 0);
	const markedCount = useDeck((s) => s.deck?.cards.filter((c) => c.marca).length ?? 0);
	const sheets = usePlan((s) => s.plan?.sheets ?? 0);
	const latest = useUi((s) => s.ultimaAccion);
	const [visible, setVisible] = useState(latest);

	useEffect(() => {
		setVisible(latest);
		if (!latest) return;
		const id = setTimeout(() => useUi.getState().anunciar(null), 8000);
		return () => clearTimeout(id);
	}, [latest]);

	return (
		<footer className="flex min-h-11 shrink-0 flex-col justify-center gap-1 border-t px-2.5 py-1.5 text-[11px] landscape:[[data-formato=movil][data-teclado]_&]:hidden">
			{job ? (
				<>
					<div className="flex items-center gap-2">
						<Icon icon="lucide:loader-2" className="size-3.5 animate-spin text-primary" />
						<span className="flex-1 truncate">{job.fase}</span>
						{job.total > 0 && (
							<span className="font-mono text-muted-foreground">
								{job.hechas}/{job.total}
							</span>
						)}
						<Button size="xs" variant="ghost" onClick={cancelJob} disabled={!job.jobId}>
							<Icon icon="lucide:x" />
							{t("Cancel")}
						</Button>
					</div>
					<Progress value={job.total ? (job.hechas / job.total) * 100 : 0} className="h-1" />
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
