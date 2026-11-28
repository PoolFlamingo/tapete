import { useState } from "react";
import { toast } from "sonner";
import type { BleedMode } from "@/bindings/BleedMode";
import type { Duplex } from "@/bindings/Duplex";
import type { EdgeMode } from "@/bindings/EdgeMode";
import type { ExportEstimate } from "@/bindings/ExportEstimate";
import type { PaperFormat } from "@/bindings/PaperFormat";
import type { PrintSettings } from "@/bindings/PrintSettings";
import type { Quality } from "@/bindings/Quality";
import { AdaptiveDialog } from "@/components/adaptive-dialog";
import {
	FieldSection,
	NumberField,
	Row,
	SelectField,
	type SelectOption,
	SliderRow,
	SwitchRow,
} from "@/components/fields";
import { Icon } from "@/components/icon";
import { LanguagePicker } from "@/components/language-picker";
import { useLang } from "@/components/language-provider";
import { Button } from "@/components/ui/button";
import {
	Dialog,
	DialogDescription,
	DialogFooter,
	DialogHeader,
	DialogTitle,
} from "@/components/ui/dialog";
import { Progress } from "@/components/ui/progress";
import { ScrollArea } from "@/components/ui/scroll-area";
import { ToggleGroup, ToggleGroupItem } from "@/components/ui/toggle-group";
import { WithHelp } from "@/components/with-help";
import { cancelJob } from "@/features/decklist/actions";
import { setDesignLanguage } from "@/features/design/renumber";
import { useFormFactor } from "@/lib/form-factor";
import { call } from "@/lib/ipc";
import { useDeck } from "@/stores/deck-store";
import { useJob } from "@/stores/job-store";
import { usePlan } from "@/stores/plan-store";
import { askDestination, exportCalibration, exportTo, megabytes, needsWarning } from "./actions";
import { AlignRows } from "./align-rows";
import { ExportMenu } from "./export-menu";
import { PrintPresets } from "./presets";

const SIZES = {
	mtg: { widthMm: 63, heightMm: 88 },
	poker: { widthMm: 63.5, heightMm: 88.9 },
	funda: { widthMm: 65, heightMm: 90 },
};

/**
 * **Panel derecho**: todo lo que decide cómo sale el papel. Cada cambio va
 * al deck (se guarda con él y se deshace con Ctrl+Z) y la vista se recalcula.
 */
export function ExportPanel() {
	const { t, mensaje: message } = useLang();
	const mobile = useFormFactor().tamano === "movil";
	const s = useDeck((st) => st.deck?.settings);
	// Sin cartas no hay nada que imprimir (los huecos no cuentan).
	const empty = useDeck((st) => !st.deck?.cards.some((c) => c.source.kind !== "blank"));
	const setSettings = useDeck((st) => st.setAjustes);
	const rows = usePlan((st) => st.plan?.grid.rows ?? 3);
	const hasLargeCards = usePlan((st) => !!st.plan?.bigGrid);
	const job = useJob((st) => st.actual);
	const [notice, setNotice] = useState<{ destino: string; estimacion: ExportEstimate } | null>(
		null,
	);
	if (!s) return <section className="h-full" />;

	const put = <K extends keyof PrintSettings>(k: K, v: PrintSettings[K]) =>
		setSettings((a) => ({ ...a, [k]: v }));
	const attempt = (f: () => Promise<unknown>) => () => {
		f().catch((e) => toast.error(message(e)));
	};

	const exporting = job?.tipo === "exportar";
	const runExport = attempt(async () => {
		const destination = await askDestination(t);
		if (!destination) return;
		const deck = useDeck.getState().deck;
		if (!deck) return;
		const estimate = await call("export_estimate", { deck });
		if (needsWarning(estimate)) {
			setNotice({ destino: destination, estimacion: estimate });
			return;
		}
		await exportTo(destination, t);
	});

	const papers: SelectOption<PaperFormat>[] = [
		{ valor: "A3", etiqueta: "A3", grupo: "DIN / ISO" },
		{ valor: "A4", etiqueta: "A4", grupo: "DIN / ISO" },
		{ valor: "A5", etiqueta: "A5", grupo: "DIN / ISO" },
		{ valor: "Letter", etiqueta: "Letter", grupo: t("EE. UU.") },
		{ valor: "Legal", etiqueta: "Legal", grupo: t("EE. UU.") },
		{ valor: "Tabloid", etiqueta: "Tabloid", grupo: t("EE. UU.") },
		{ valor: "Photo4x6", etiqueta: "4×6″", grupo: t("Foto") },
		{ valor: "Photo5x7", etiqueta: "5×7″", grupo: t("Foto") },
		{ valor: "Photo8x10", etiqueta: "8×10″", grupo: t("Foto") },
		{ valor: "Photo8x12", etiqueta: "8×12″", grupo: t("Foto") },
	];
	const duplex: SelectOption<Duplex>[] = [
		{ valor: "off", etiqueta: t("Una cara") },
		{ valor: "longEdge", etiqueta: t("Dúplex, borde largo") },
	];
	const modes: SelectOption<EdgeMode>[] = [
		{ valor: "contrastEdges", etiqueta: t("Contraste") },
		{ valor: "solidBlack", etiqueta: t("Negro sólido") },
		{ valor: "threshold", etiqueta: t("Umbral") },
	];
	const bleedModes: SelectOption<BleedMode>[] = [
		{ valor: "clamp", etiqueta: t("Repetir el borde") },
		{ valor: "mirror", etiqueta: t("En espejo") },
	];
	const sizeClass =
		s.cardSize.widthMm === 65 ? "funda" : s.cardSize.widthMm === 63.5 ? "poker" : "mtg";
	const edge = s.edgeDarkening;
	const guides = s.cutGuides;

	return (
		<section className="flex h-full min-h-0 flex-col [&_[data-slot=button]]:text-xs [&_button[data-slot=tooltip-trigger]]:text-xs">
			<div className="flex flex-col gap-2 border-b p-2.5" data-tutorial="exportar-boton">
				{/* Móvil: el título ya es la pestaña «Exportar» de arriba. */}
				{!mobile && (
					<h2 className="text-[11px] font-semibold tracking-widest text-muted-foreground uppercase">
						{t("Exportar")}
					</h2>
				)}
				{exporting ? (
					<div className="flex flex-col gap-1.5">
						<div className="flex items-center gap-2 text-xs">
							<Icon icon="lucide:loader-2" className="size-3.5 animate-spin text-primary" />
							<span className="flex-1 truncate">{job.fase}</span>
							{job.total > 0 && (
								<span className="font-mono text-[11px] text-muted-foreground">
									{job.hechas}/{job.total}
								</span>
							)}
						</div>
						<Progress value={job.total ? (job.hechas / job.total) * 100 : 0} className="h-1.5" />
						<Button size="sm" variant="outline" onClick={cancelJob} disabled={!job.jobId}>
							<Icon icon="lucide:x" />
							{t("Cancelar exportación")}
						</Button>
					</div>
				) : (
					// El botón partido: el PDF y, en los tres puntos, las demás formas.
					<div className="flex">
						<WithHelp
							content={empty ? t("El deck está vacío.") : null}
							className="[[data-tactil]_&]:min-w-0 [[data-tactil]_&]:flex-1"
						>
							<span className="flex min-w-0 flex-1">
								<Button
									onClick={runExport}
									disabled={job !== null || empty}
									className="min-w-0 flex-1 rounded-r-none !text-sm"
								>
									<Icon icon="lucide:file-down" />
									{t("Exportar PDF")}
								</Button>
							</span>
						</WithHelp>
						<ExportMenu deshabilitado={job !== null} />
					</div>
				)}
			</div>

			<ScrollArea className="min-h-0 flex-1">
				<div className="flex flex-col gap-2.5 p-2.5" data-tutorial="exportar-ajustes">
					<FieldSection
						id="exp-pdf"
						titulo={t("PDF")}
						icono={<Icon icon="lucide:file-output" className="size-3.5" />}
					>
						<Row etiqueta={t("Calidad")}>
							<ToggleGroup
								type="single"
								variant="outline"
								size="sm"
								value={s.quality}
								onValueChange={(v) => v && put("quality", v as Quality)}
							>
								{(["dpi300", "dpi600", "dpi900"] as const).map((q) => (
									<ToggleGroupItem
										key={q}
										value={q}
										className="h-7 px-2 text-[11px] [[data-tactil]_&]:h-11"
									>
										{q.slice(3)}
									</ToggleGroupItem>
								))}
							</ToggleGroup>
						</Row>
						<Row etiqueta={t("Imágenes")}>
							<ToggleGroup
								type="single"
								variant="outline"
								size="sm"
								value={s.encoding.format}
								onValueChange={(v) =>
									(v === "jpeg" || v === "png") && put("encoding", { ...s.encoding, format: v })
								}
							>
								<ToggleGroupItem
									value="jpeg"
									className="h-7 px-2 text-[11px] [[data-tactil]_&]:h-11"
								>
									JPEG
								</ToggleGroupItem>
								<ToggleGroupItem
									value="png"
									className="h-7 px-2 text-[11px] [[data-tactil]_&]:h-11"
								>
									PNG
								</ToggleGroupItem>
							</ToggleGroup>
						</Row>
						<Row
							etiqueta={t("Idioma de las cartas diseñadas")}
							ayuda={t(
								"En qué idioma salen en el PDF y en la vista previa las cartas hechas con el diseñador (PROXY). Las imágenes no se tocan.",
							)}
						>
							<LanguagePicker
								valor={s.designLang}
								onCambio={(l) => void setDesignLanguage(l, t, message)}
								ancho="w-40"
								ariaLabel={t("Idioma de las cartas diseñadas")}
							/>
						</Row>
						{s.encoding.format === "jpeg" && (
							<SliderRow
								etiqueta={t("Calidad JPEG")}
								valor={s.encoding.jpegQuality}
								min={60}
								max={100}
								onChange={(v) => put("encoding", { ...s.encoding, jpegQuality: v })}
							/>
						)}
						<Row
							etiqueta={t("Partir cada")}
							ayuda={t("Un PDF por cada N hojas. Vacío: un solo fichero.")}
						>
							<NumberField
								valor={s.splitEvery}
								onChange={(v) => put("splitEvery", v === null || v < 1 ? null : Math.round(v))}
								min={1}
								max={500}
								paso={1}
								sufijo={t("hojas")}
								ancho="w-28"
								vacioEsNulo
								placeholder="—"
							/>
						</Row>
					</FieldSection>

					<FieldSection
						id="exp-duplex"
						titulo={t("Doble cara")}
						icono={<Icon icon="lucide:layers" className="size-3.5" />}
					>
						<Row etiqueta={t("Impresión")}>
							<SelectField
								valor={s.duplex}
								opciones={duplex}
								onChange={(v) => put("duplex", v)}
								ancho="w-44"
							/>
						</Row>
						<SwitchRow
							etiqueta={t("Pares DFC intercalados")}
							ayuda={t("Las dos caras de cada carta de doble cara, en casillas seguidas")}
							valor={s.interleaveDfc}
							onChange={(v) => put("interleaveDfc", v)}
						/>
						{hasLargeCards && (
							<SwitchRow
								etiqueta={t("Reverso del deck en las cartas grandes")}
								ayuda={t(
									"Planos, planes y Vanguard van en sus propias hojas al final. Apagado, su dorso sale en blanco.",
								)}
								valor={s.bigCardsBack}
								onChange={(v) => put("bigCardsBack", v)}
							/>
						)}
						<Button size="sm" variant="outline" onClick={attempt(() => exportCalibration(t))}>
							<Icon icon="lucide:crosshair" />
							{t("Hoja de calibración")}
						</Button>
					</FieldSection>

					<FieldSection
						id="exp-pagina"
						titulo={t("Página")}
						icono={<Icon icon="lucide:printer" className="size-3.5" />}
					>
						<Row etiqueta={t("Papel")}>
							<SelectField
								valor={s.paper}
								opciones={papers}
								onChange={(v) => put("paper", v)}
								ancho="w-28"
							/>
						</Row>
						<SwitchRow
							etiqueta={t("Apaisado")}
							valor={s.landscape}
							onChange={(v) => put("landscape", v)}
						/>
						<Row
							etiqueta={t("Tamaño de carta")}
							ayuda={t(
								"65 × 90 mm llena justa una funda: es como 1 mm de sangrado, pero con la imagen entera a ese tamaño en vez del borde repetido.",
							)}
						>
							<SelectField
								valor={sizeClass}
								opciones={[
									{ valor: "mtg", etiqueta: "63 × 88 mm" },
									{ valor: "poker", etiqueta: "63,5 × 88,9 mm" },
									{ valor: "funda", etiqueta: "65 × 90 mm" },
								]}
								onChange={(v) => put("cardSize", SIZES[v])}
								ancho="w-36"
							/>
						</Row>
						<Row etiqueta={t("Margen mínimo")}>
							<NumberField
								valor={s.minMarginMm}
								onChange={(v) => put("minMarginMm", v ?? 0)}
								min={0}
								max={40}
								sufijo="mm"
							/>
						</Row>
					</FieldSection>

					<FieldSection
						id="exp-sangrado"
						titulo={t("Separación y sangrado")}
						icono={<Icon icon="lucide:crop" className="size-3.5" />}
					>
						<Row etiqueta={t("Separación")} ayuda={t("Espacio entre cartas")}>
							<NumberField
								valor={s.gapMm}
								onChange={(v) => put("gapMm", v ?? 0)}
								min={0}
								max={20}
								sufijo="mm"
							/>
						</Row>
						<Row
							etiqueta={t("Sangrado")}
							ayuda={t(
								"Imagen extra fuera del corte, para que no queden filos blancos. Entre cartas se limita a la mitad de la separación.",
							)}
						>
							<NumberField
								valor={s.bleedMm}
								onChange={(v) => put("bleedMm", v ?? 0)}
								min={0}
								max={5}
								sufijo="mm"
							/>
						</Row>
						<Row etiqueta={t("Relleno del sangrado")}>
							<SelectField
								valor={s.bleedMode}
								opciones={bleedModes}
								onChange={(v) => put("bleedMode", v)}
							/>
						</Row>
						<SwitchRow
							etiqueta={t("Rellenar las esquinas")}
							ayuda={t(
								"Pinta del color del borde las esquinas redondeadas (transparentes o claras) de las imágenes, para que no salgan triángulos blancos al sangrar o recortar. Apagado, quedan del color del papel.",
							)}
							valor={s.fillCorners}
							onChange={(v) => put("fillCorners", v)}
						/>
						<SwitchRow
							etiqueta={t("Sangrado en los reversos")}
							valor={s.bleedOnBacks}
							onChange={(v) => put("bleedOnBacks", v)}
						/>
					</FieldSection>

					<FieldSection
						id="exp-guias"
						titulo={t("Guías de corte")}
						icono={<Icon icon="lucide:scissors" className="size-3.5" />}
					>
						<SwitchRow
							etiqueta={t("Dibujar guías")}
							valor={guides.enabled}
							onChange={(v) => put("cutGuides", { ...guides, enabled: v })}
						/>
						{guides.enabled && (
							<>
								<Row etiqueta={t("Color")}>
									<input
										type="color"
										value={guides.color}
										onChange={(e) => put("cutGuides", { ...guides, color: e.target.value })}
										aria-label={t("Color")}
										className="h-7 w-12 cursor-pointer rounded-md border bg-transparent p-0.5 [[data-tactil]_&]:h-11"
									/>
								</Row>
								<Row etiqueta={t("Grosor")}>
									<NumberField
										valor={guides.widthPx}
										onChange={(v) => put("cutGuides", { ...guides, widthPx: v ?? 0.5 })}
										min={0.1}
										max={5}
										sufijo="px"
									/>
								</Row>
								<Row etiqueta={t("Separación del borde")}>
									<NumberField
										valor={guides.offsetMm}
										onChange={(v) => put("cutGuides", { ...guides, offsetMm: v ?? 0 })}
										min={0}
										max={20}
										sufijo="mm"
									/>
								</Row>
								<SliderRow
									etiqueta={t("Longitud")}
									valor={guides.lengthMm}
									min={1}
									max={30}
									paso={0.5}
									sufijo=" mm"
									onChange={(v) => put("cutGuides", { ...guides, lengthMm: v })}
								/>
							</>
						)}
					</FieldSection>

					<FieldSection
						id="exp-bordes"
						titulo={t("Oscurecer bordes")}
						icono={<Icon icon="lucide:contrast" className="size-3.5" />}
						abiertaAlPrincipio={false}
					>
						<SwitchRow
							etiqueta={t("Oscurecer los bordes claros")}
							ayuda={t("Para escaneos viejos con el borde negro agrisado")}
							valor={edge.enabled}
							onChange={(v) => put("edgeDarkening", { ...edge, enabled: v })}
						/>
						{edge.enabled && (
							<>
								<Row etiqueta={t("Modo")}>
									<SelectField
										valor={edge.mode}
										opciones={modes}
										onChange={(v) => put("edgeDarkening", { ...edge, mode: v })}
									/>
								</Row>
								<SliderRow
									etiqueta={t("Cantidad")}
									valor={edge.amount}
									min={0}
									max={100}
									sufijo=" %"
									onChange={(v) => put("edgeDarkening", { ...edge, amount: v })}
								/>
								<SliderRow
									etiqueta={t("Ancho de la banda")}
									valor={edge.widthPct}
									min={1}
									max={20}
									paso={0.5}
									sufijo=" %"
									onChange={(v) => put("edgeDarkening", { ...edge, widthPct: v })}
								/>
								<SwitchRow
									etiqueta={t("Detectar el tipo de borde")}
									ayuda={t("No toca las cartas de borde blanco, sin borde o de arte completo")}
									valor={edge.autoDetect}
									onChange={(v) => put("edgeDarkening", { ...edge, autoDetect: v })}
								/>
								<SwitchRow
									etiqueta={t("En cartas de Scryfall")}
									valor={edge.applyScryfall}
									onChange={(v) => put("edgeDarkening", { ...edge, applyScryfall: v })}
								/>
								<SwitchRow
									etiqueta={t("En imágenes propias")}
									valor={edge.applyUploads}
									onChange={(v) => put("edgeDarkening", { ...edge, applyUploads: v })}
								/>
								<SwitchRow
									etiqueta={t("En los reversos")}
									valor={edge.applyBacks}
									onChange={(v) => put("edgeDarkening", { ...edge, applyBacks: v })}
								/>
							</>
						)}
					</FieldSection>

					<FieldSection
						id="exp-filas"
						titulo={t("Alinear filas")}
						icono={<Icon icon="lucide:rows-3" className="size-3.5" />}
						abiertaAlPrincipio={false}
					>
						<AlignRows filas={rows} />
					</FieldSection>

					<FieldSection
						id="exp-presets"
						titulo={t("Presets de impresión")}
						icono={<Icon icon="lucide:bookmark" className="size-3.5" />}
						abiertaAlPrincipio={false}
					>
						<p className="text-[11px] text-muted-foreground">
							{t(
								"Guarda todos los ajustes de esta columna con un nombre para usarlos en otros decks.",
							)}
						</p>
						<PrintPresets />
					</FieldSection>

					<p className="flex items-start gap-1.5 px-1 text-[10px] text-muted-foreground">
						<Icon icon="lucide:ruler" className="mt-px size-3 shrink-0" />
						{t("Imprime al 100 % (sin «ajustar a la página») para que las medidas salgan exactas.")}
					</p>
				</div>
			</ScrollArea>

			<Dialog open={notice !== null} onOpenChange={(o) => !o && setNotice(null)}>
				<AdaptiveDialog compacto className="sm:max-w-md" cambiosSinGuardar={false}>
					<DialogHeader>
						<DialogTitle>{t("El PDF va a ser muy grande")}</DialogTitle>
						<DialogDescription>
							{t("Unos {mb} con {n} imágenes. Puedes bajar la calidad o exportar igualmente.", {
								mb: megabytes(notice?.estimacion.bytes ?? 0),
								n: notice?.estimacion.images ?? 0,
							})}
							{notice?.estimacion.lowMemory &&
								` ${t("A tu equipo le queda poca memoria libre para esto: la app podría cerrarse.")}`}
						</DialogDescription>
					</DialogHeader>
					<DialogFooter className="sm:flex-wrap">
						<Button
							size="sm"
							variant="outline"
							onClick={() => {
								const d = notice?.destino;
								setNotice(null);
								setSettings((a) => ({ ...a, encoding: { format: "jpeg", jpegQuality: 90 } }));
								if (d) void attempt(() => exportTo(d, t))();
							}}
						>
							{t("Bajar a JPEG 90")}
						</Button>
						<Button
							size="sm"
							variant="outline"
							onClick={() => {
								const d = notice?.destino;
								setNotice(null);
								setSettings((a) => ({ ...a, quality: "dpi300" }));
								if (d) void attempt(() => exportTo(d, t))();
							}}
						>
							{t("Bajar a 300 PPP")}
						</Button>
						<Button
							size="sm"
							onClick={() => {
								const d = notice?.destino;
								setNotice(null);
								if (d) void attempt(() => exportTo(d, t))();
							}}
						>
							{t("Exportar igualmente")}
						</Button>
					</DialogFooter>
				</AdaptiveDialog>
			</Dialog>
		</section>
	);
}
