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

/** Idiomas de Scryfall, con su nombre propio (no se traducen). */
const LANGUAGES: SelectOption<string>[] = SCRYFALL_LANGUAGES.map((i) => ({
	valor: i.codigo,
	etiqueta: i.nativo,
}));

function formatMegabytes(b: number) {
	return `${(b / 1024 / 1024).toFixed(b > 100 * 1024 * 1024 ? 0 : 1)} MB`;
}

/**
 * **Panel izquierdo**: la lista de cartas y todo lo que mete cartas en el
 * deck (cargar, añadir, importar, subir imágenes propias).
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
				.anunciar(t("Lista importada de Archidekt ({n} cartas)", { n: r.list.cardCount }));
			setUrl("");
		} finally {
			setImporting(false);
		}
	});

	const askClearCache = guarded(async () => {
		setCacheToClear(await call("cache_stats", {}));
	});

	const policies: SelectOption<ImagePolicy>[] = [
		{ valor: "withImage", etiqueta: t("Con imagen") },
		{ valor: "bestAvailable", etiqueta: t("La mejor disponible") },
		{ valor: "highresOnly", etiqueta: t("Solo alta resolución") },
	];
	const qualities: SelectOption<string>[] = [
		{ valor: "244", etiqueta: t("Baja (244 px)") },
		{ valor: "488", etiqueta: t("Normal (488 px)") },
		{ valor: "672", etiqueta: t("Alta (672 px)") },
		{ valor: "745", etiqueta: t("Máxima (745 px)") },
	];

	const dialogs = (
		<>
			<ConfirmDialog
				abierto={confirmLoad}
				onCerrar={() => setConfirmLoad(false)}
				titulo={t("¿Reemplazar las cartas del deck?")}
				descripcion={t(
					"Las cartas actuales se cambian por las de la lista. Se puede deshacer con Ctrl+Z.",
				)}
				accion={t("Reemplazar")}
				onConfirmar={() => {
					if (dontAsk) ui.setPreferencia("pedirConfirmacionAlCargar", false);
					void load();
				}}
			>
				<label className="flex items-center gap-2 text-xs">
					<Checkbox checked={dontAsk} onCheckedChange={(v) => setDontAsk(v === true)} />
					{t("No volver a preguntar")}
				</label>
			</ConfirmDialog>

			<ConfirmDialog
				abierto={cacheToClear !== null}
				onCerrar={() => setCacheToClear(null)}
				titulo={t("¿Limpiar la caché de miniaturas?")}
				descripcion={t(
					"Ocupa {mb} en {n} ficheros. Se vuelven a generar al verlas. Las imágenes de tus decks no se tocan.",
					{ mb: formatMegabytes(cacheToClear?.bytes ?? 0), n: cacheToClear?.files ?? 0 },
				)}
				accion={t("Limpiar")}
				onConfirmar={guarded(async () => {
					const r = await call("cache_clear", {});
					useUi.getState().anunciar(t("Caché limpiada ({mb})", { mb: formatMegabytes(r.bytes) }));
				})}
			/>
		</>
	);

	const listButtons = (
		<>
			<WithTooltip content={t("Ver un set entero y elegir cartas")}>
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
			<WithTooltip content={t("Poner una lista de ejemplo")}>
				<Button
					size="xs"
					variant="ghost"
					onClick={() => setWithoutHistory({ decklistText: EXAMPLE })}
					disabled={busy}
				>
					<Icon icon="lucide:file-text" />
					{t("Ejemplo")}
				</Button>
			</WithTooltip>
			<WithTooltip content={t("Vaciar el cuadro (las cartas del deck no se tocan)")}>
				<Button
					size="xs"
					variant="ghost"
					onClick={() => setWithoutHistory({ decklistText: "" })}
					disabled={busy || text === ""}
				>
					<Icon icon="lucide:eraser" />
					{t("Limpiar")}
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
				<span>{parsed ? t("{n} cartas en la lista", { n: parsed.cardCount }) : " "}</span>
				{parsed && parsed.invalidCount > 0 && (
					<span className="text-destructive">
						{t("{n} líneas sin entender", { n: parsed.invalidCount })}
					</span>
				)}
			</div>
			<div className="grid grid-cols-[1fr_auto] gap-1.5">
				<Button size="sm" onClick={pressLoad} disabled={busy || !parsed?.cardCount}>
					<Icon icon="lucide:download" />
					{t("Cargar lista")}
				</Button>
				<WithTooltip content={t("Añadir estas cartas al final del deck")}>
					<Button
						size="sm"
						variant="outline"
						onClick={guarded(() => loadList(text, "anadir", t))}
						disabled={busy || !parsed?.cardCount}
					>
						<Icon icon="lucide:plus" />
						{t("Añadir")}
					</Button>
				</WithTooltip>
			</div>
			<div className="flex items-center justify-between gap-2">
				<label className="flex items-center gap-2 text-xs">
					<Checkbox
						checked={ui.addTokens}
						onCheckedChange={(v) => ui.setPreferencia("addTokens", v === true)}
					/>
					{t("Añadir tokens automáticamente")}
				</label>
				<WithHelp
					content={t(
						"Busca las fichas que crean las cartas del deck ya cargado (también las propias vinculadas) y te deja elegir cuáles añadir.",
					)}
				>
					<Button
						size="xs"
						variant="ghost"
						onClick={() => useUi.getState().abrir({ tipo: "fichas" })}
						disabled={busy || !hasCards}
					>
						<Icon icon="lucide:coins" />
						{t("Detectar fichas")}
					</Button>
				</WithHelp>
			</div>
		</>
	);
	const sections = (
		<>
			<FieldSection
				id="importar"
				titulo={t("Importar desde URL")}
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
						{t("Importar")}
					</Button>
				</div>
				<label className="flex items-center gap-2 text-xs">
					<Checkbox checked={withSideboard} onCheckedChange={(v) => setWithSideboard(v === true)} />
					{t("Incluir el banquillo")}
				</label>
				<p className="text-[11px] text-muted-foreground">
					{t("Archidekt. De Moxfield no se puede: copia la lista y pégala arriba.")}
				</p>
			</FieldSection>

			<FieldSection
				id="propias"
				titulo={t("Imágenes propias")}
				icono={<Icon icon="lucide:image-plus" className="size-3.5" />}
			>
				<div className="grid grid-cols-2 gap-1.5">
					<Button size="sm" variant="outline" onClick={guarded(() => uploadCustomCards(t))}>
						<Icon icon="lucide:upload" />
						{t("Subir cartas")}
					</Button>
					<Button size="sm" variant="outline" onClick={guarded(() => uploadCardBack(t))}>
						<Icon icon="lucide:square-stack" />
						{t("Subir reverso")}
					</Button>
				</div>
				<Button size="xs" variant="ghost" onClick={guarded(() => genericCardBack(t))}>
					<Icon icon="lucide:refresh-cw" />
					{t("Volver al reverso genérico")}
				</Button>
				<div className="flex flex-col gap-1.5">
					<WithHelp
						className="[[data-tactil]_&]:[&>button:first-child]:flex-1"
						content={t(
							"Busca en Scryfall la carta real de cada imagen propia (por el nombre del fichero o leyendo la carta: el título, el nombre original del pie o cualquier línea) y te enseña lo que ha encontrado para que lo revises antes de vincular. Con varias cartas seleccionadas, de partida solo esas.",
						)}
					>
						<Button
							size="sm"
							variant="outline"
							onClick={() => {
								const sel = useUi.getState().seleccion;
								// Una sola carta seleccionada suele ser de un clic
								// anterior (duplicar, el menú…): de partida, todo el
								// deck; el diálogo deja elegir.
								useUi.getState().abrir({
									tipo: "vincularLote",
									ids: sel.length > 0 ? sel : undefined,
									soloSeleccion: sel.length > 1,
								});
							}}
							disabled={busy}
						>
							<Icon icon="lucide:link-2" />
							{t("Vincular con una carta")}
						</Button>
					</WithHelp>
				</div>
				<p className="text-[11px] text-muted-foreground">
					{t(
						"También puedes arrastrar imágenes a la vista previa: sobre una carta la reemplazan; fuera, se añaden.",
					)}
				</p>
			</FieldSection>

			<FieldSection
				id="opciones"
				titulo={t("Opciones")}
				icono={<Icon icon="lucide:languages" className="size-3.5" />}
			>
				<Row etiqueta={t("Idioma de las cartas")}>
					<SelectField
						valor={ui.lang}
						opciones={LANGUAGES}
						onChange={(v) => ui.setPreferencia("lang", v)}
						ariaLabel={t("Idioma de las cartas")}
					/>
				</Row>
				<Row
					etiqueta={t("Imágenes")}
					ayuda={t("Qué impresión se elige cuando la lista no dice el set")}
				>
					<SelectField
						valor={ui.imagePolicy}
						opciones={policies}
						onChange={(v) => ui.setPreferencia("imagePolicy", v)}
						ariaLabel={t("Imágenes")}
					/>
				</Row>
				<Row
					etiqueta={t("Calidad de la vista previa")}
					ayuda={t("Solo la pantalla. El PDF siempre sale a la resolución de exportación.")}
				>
					<SelectField
						valor={String(ui.calidadVista)}
						opciones={qualities}
						onChange={(v) => ui.setPreferencia("calidadVista", Number(v) as ThumbnailWidth)}
						ariaLabel={t("Calidad de la vista previa")}
					/>
				</Row>
				<SwitchRow
					etiqueta={t("Preguntar antes de reemplazar las cartas")}
					valor={ui.pedirConfirmacionAlCargar}
					onChange={(v) => ui.setPreferencia("pedirConfirmacionAlCargar", v)}
				/>
				<WithHelp
					className="[[data-tactil]_&]:[&>button:first-child]:flex-1"
					content={t("Vuelve a pedir las cartas no fijadas en el idioma elegido")}
				>
					<Button
						size="sm"
						variant="outline"
						onClick={guarded(() => reapplyLanguage(t))}
						disabled={busy || !hasCards}
					>
						<Icon icon="lucide:languages" />
						{t("Reaplicar idioma")}
					</Button>
				</WithHelp>
				<Button size="xs" variant="ghost" onClick={askClearCache}>
					<Icon icon="lucide:trash-2" />
					{t("Limpiar caché de miniaturas")}
				</Button>
			</FieldSection>
		</>
	);

	if (mobile)
		return (
			<section className="flex h-full min-h-0 flex-col [&_[data-slot=button]]:text-xs [&_button[data-slot=tooltip-trigger]]:text-xs">
				{/* Móvil: la barra de arriba de siempre y debajo todo en una sola
				    columna que se desplaza (sin el asa: con el dedo no se reparte el alto). */}
				<TopBar
					titulo={t("Lista de cartas")}
					className="landscape:[[data-formato=movil][data-teclado]_&]:hidden"
				>
					<Button
						size="icon-sm"
						variant="ghost"
						onClick={() => useUi.getState().abrir({ tipo: "sets" })}
						disabled={busy}
						aria-label={t("Ver un set entero y elegir cartas")}
					>
						<Icon icon="lucide:grid-3x3" />
					</Button>
					<MenuButton etiqueta={t("Más acciones")} titulo={t("Lista de cartas")}>
						<MenuRow
							icono="lucide:file-text"
							texto={t("Poner una lista de ejemplo")}
							onClick={() => setWithoutHistory({ decklistText: EXAMPLE })}
							disabled={busy}
						/>
						<MenuRow
							icono="lucide:eraser"
							texto={t("Vaciar el cuadro (las cartas del deck no se tocan)")}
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
					{t("Lista de cartas")}
				</h2>
				{listButtons}
			</div>

			{/* El cuadro de la lista y lo de debajo, con un asa entre medias para
			    darle al cuadro el alto que se quiera (se recuerda). */}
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

/** El pie: el trabajo en marcha (con «Cancelar») o el resumen y la última acción. */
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
							{t("Cancelar")}
						</Button>
					</div>
					<Progress value={job.total ? (job.hechas / job.total) * 100 : 0} className="h-1" />
				</>
			) : (
				<div className="flex items-center gap-2">
					<span className="font-medium">
						{t("{n} cartas · {p} hojas", { n: cards, p: sheets })}
						{markedCount > 0 && (
							<WithHelp
								content={t(
									"Marcadas como variante de diseño, opcional, banquillo o copia: se imprimen, pero no cuentan para el mazo.",
								)}
							>
								<span className="text-muted-foreground">
									{" "}
									· {t("{n} marcadas", { n: markedCount })}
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
