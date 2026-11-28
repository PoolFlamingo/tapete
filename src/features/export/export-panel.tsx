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
 * **Right panel**: everything that decides how the paper comes out. Each change goes to the deck
 * (saved with it and undone with Ctrl+Z) and the preview is recomputed.
 */
export function ExportPanel() {
	const { t, mensaje: message } = useLang();
	const mobile = useFormFactor().tamano === "movil";
	const s = useDeck((st) => st.deck?.settings);
	// With no cards there is nothing to print (empty slots do not count).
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
		{ valor: "Letter", etiqueta: "Letter", grupo: t("US") },
		{ valor: "Legal", etiqueta: "Legal", grupo: t("US") },
		{ valor: "Tabloid", etiqueta: "Tabloid", grupo: t("US") },
		{ valor: "Photo4x6", etiqueta: "4×6″", grupo: t("Photo") },
		{ valor: "Photo5x7", etiqueta: "5×7″", grupo: t("Photo") },
		{ valor: "Photo8x10", etiqueta: "8×10″", grupo: t("Photo") },
		{ valor: "Photo8x12", etiqueta: "8×12″", grupo: t("Photo") },
	];
	const duplex: SelectOption<Duplex>[] = [
		{ valor: "off", etiqueta: t("Single-sided") },
		{ valor: "longEdge", etiqueta: t("Duplex, long edge") },
	];
	const modes: SelectOption<EdgeMode>[] = [
		{ valor: "contrastEdges", etiqueta: t("Contrast") },
		{ valor: "solidBlack", etiqueta: t("Solid black") },
		{ valor: "threshold", etiqueta: t("Threshold") },
	];
	const bleedModes: SelectOption<BleedMode>[] = [
		{ valor: "clamp", etiqueta: t("Repeat the edge") },
		{ valor: "mirror", etiqueta: t("Mirrored") },
	];
	const sizeClass =
		s.cardSize.widthMm === 65 ? "funda" : s.cardSize.widthMm === 63.5 ? "poker" : "mtg";
	const edge = s.edgeDarkening;
	const guides = s.cutGuides;

	return (
		<section className="flex h-full min-h-0 flex-col [&_[data-slot=button]]:text-xs [&_button[data-slot=tooltip-trigger]]:text-xs">
			<div className="flex flex-col gap-2 border-b p-2.5" data-tutorial="exportar-boton">
				{/* Mobile: the title is already the “Export” tab above. */}
				{!mobile && (
					<h2 className="text-[11px] font-semibold tracking-widest text-muted-foreground uppercase">
						{t("Export")}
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
							{t("Cancel export")}
						</Button>
					</div>
				) : (
					// The split button: the PDF and, in the three dots, the other ways.
					<div className="flex">
						<WithHelp
							content={empty ? t("The deck is empty.") : null}
							className="[[data-tactil]_&]:min-w-0 [[data-tactil]_&]:flex-1"
						>
							<span className="flex min-w-0 flex-1">
								<Button
									onClick={runExport}
									disabled={job !== null || empty}
									className="min-w-0 flex-1 rounded-r-none !text-sm"
								>
									<Icon icon="lucide:file-down" />
									{t("Export PDF")}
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
						<Row etiqueta={t("Quality")}>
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
						<Row etiqueta={t("Images")}>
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
							etiqueta={t("Language of designed cards")}
							ayuda={t(
								"The language designed cards (PROXY) come out in, in the PDF and the preview. Images are left as they are.",
							)}
						>
							<LanguagePicker
								valor={s.designLang}
								onCambio={(l) => void setDesignLanguage(l, t, message)}
								ancho="w-40"
								ariaLabel={t("Language of designed cards")}
							/>
						</Row>
						{s.encoding.format === "jpeg" && (
							<SliderRow
								etiqueta={t("JPEG quality")}
								valor={s.encoding.jpegQuality}
								min={60}
								max={100}
								onChange={(v) => put("encoding", { ...s.encoding, jpegQuality: v })}
							/>
						)}
						<Row
							etiqueta={t("Split every")}
							ayuda={t("One PDF every N sheets. Empty: a single file.")}
						>
							<NumberField
								valor={s.splitEvery}
								onChange={(v) => put("splitEvery", v === null || v < 1 ? null : Math.round(v))}
								min={1}
								max={500}
								paso={1}
								sufijo={t("sheets")}
								ancho="w-28"
								vacioEsNulo
								placeholder="—"
							/>
						</Row>
					</FieldSection>

					<FieldSection
						id="exp-duplex"
						titulo={t("Double-sided")}
						icono={<Icon icon="lucide:layers" className="size-3.5" />}
					>
						<Row etiqueta={t("Printing")}>
							<SelectField
								valor={s.duplex}
								opciones={duplex}
								onChange={(v) => put("duplex", v)}
								ancho="w-44"
							/>
						</Row>
						<SwitchRow
							etiqueta={t("Interleaved DFC pairs")}
							ayuda={t("Both faces of each double-faced card, in consecutive slots")}
							valor={s.interleaveDfc}
							onChange={(v) => put("interleaveDfc", v)}
						/>
						{hasLargeCards && (
							<SwitchRow
								etiqueta={t("Deck back on large cards")}
								ayuda={t(
									"Planes, schemes and Vanguard go on their own sheets at the end. Off, their back is left blank.",
								)}
								valor={s.bigCardsBack}
								onChange={(v) => put("bigCardsBack", v)}
							/>
						)}
						<Button size="sm" variant="outline" onClick={attempt(() => exportCalibration(t))}>
							<Icon icon="lucide:crosshair" />
							{t("Calibration sheet")}
						</Button>
					</FieldSection>

					<FieldSection
						id="exp-pagina"
						titulo={t("Page")}
						icono={<Icon icon="lucide:printer" className="size-3.5" />}
					>
						<Row etiqueta={t("Paper")}>
							<SelectField
								valor={s.paper}
								opciones={papers}
								onChange={(v) => put("paper", v)}
								ancho="w-28"
							/>
						</Row>
						<SwitchRow
							etiqueta={t("Landscape")}
							valor={s.landscape}
							onChange={(v) => put("landscape", v)}
						/>
						<Row
							etiqueta={t("Card size")}
							ayuda={t(
								"65 × 90 mm fills a sleeve exactly: like 1 mm of bleed, but with the whole image at that size instead of a repeated edge.",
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
						<Row etiqueta={t("Minimum margin")}>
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
						titulo={t("Gap and bleed")}
						icono={<Icon icon="lucide:crop" className="size-3.5" />}
					>
						<Row etiqueta={t("Gap")} ayuda={t("Space between cards")}>
							<NumberField
								valor={s.gapMm}
								onChange={(v) => put("gapMm", v ?? 0)}
								min={0}
								max={20}
								sufijo="mm"
							/>
						</Row>
						<Row
							etiqueta={t("Bleed")}
							ayuda={t(
								"Extra image beyond the cut so no white edges show. Between cards it's limited to half the gap.",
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
						<Row etiqueta={t("Bleed fill")}>
							<SelectField
								valor={s.bleedMode}
								opciones={bleedModes}
								onChange={(v) => put("bleedMode", v)}
							/>
						</Row>
						<SwitchRow
							etiqueta={t("Fill corners")}
							ayuda={t(
								"Paints the rounded corners (transparent or light) of the images with the border colour, so no white triangles show when bleeding or trimming. Off, they stay the colour of the paper.",
							)}
							valor={s.fillCorners}
							onChange={(v) => put("fillCorners", v)}
						/>
						<SwitchRow
							etiqueta={t("Bleed on backs")}
							valor={s.bleedOnBacks}
							onChange={(v) => put("bleedOnBacks", v)}
						/>
					</FieldSection>

					<FieldSection
						id="exp-guias"
						titulo={t("Cut guides")}
						icono={<Icon icon="lucide:scissors" className="size-3.5" />}
					>
						<SwitchRow
							etiqueta={t("Draw guides")}
							valor={guides.enabled}
							onChange={(v) => put("cutGuides", { ...guides, enabled: v })}
						/>
						{guides.enabled && (
							<>
								<Row etiqueta={t("Colour")}>
									<input
										type="color"
										value={guides.color}
										onChange={(e) => put("cutGuides", { ...guides, color: e.target.value })}
										aria-label={t("Colour")}
										className="h-7 w-12 cursor-pointer rounded-md border bg-transparent p-0.5 [[data-tactil]_&]:h-11"
									/>
								</Row>
								<Row etiqueta={t("Thickness")}>
									<NumberField
										valor={guides.widthPx}
										onChange={(v) => put("cutGuides", { ...guides, widthPx: v ?? 0.5 })}
										min={0.1}
										max={5}
										sufijo="px"
									/>
								</Row>
								<Row etiqueta={t("Distance from the edge")}>
									<NumberField
										valor={guides.offsetMm}
										onChange={(v) => put("cutGuides", { ...guides, offsetMm: v ?? 0 })}
										min={0}
										max={20}
										sufijo="mm"
									/>
								</Row>
								<SliderRow
									etiqueta={t("Length")}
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
						titulo={t("Darken edges")}
						icono={<Icon icon="lucide:contrast" className="size-3.5" />}
						abiertaAlPrincipio={false}
					>
						<SwitchRow
							etiqueta={t("Darken light edges")}
							ayuda={t("For old scans whose black border looks grey")}
							valor={edge.enabled}
							onChange={(v) => put("edgeDarkening", { ...edge, enabled: v })}
						/>
						{edge.enabled && (
							<>
								<Row etiqueta={t("Mode")}>
									<SelectField
										valor={edge.mode}
										opciones={modes}
										onChange={(v) => put("edgeDarkening", { ...edge, mode: v })}
									/>
								</Row>
								<SliderRow
									etiqueta={t("Amount")}
									valor={edge.amount}
									min={0}
									max={100}
									sufijo=" %"
									onChange={(v) => put("edgeDarkening", { ...edge, amount: v })}
								/>
								<SliderRow
									etiqueta={t("Band width")}
									valor={edge.widthPct}
									min={1}
									max={20}
									paso={0.5}
									sufijo=" %"
									onChange={(v) => put("edgeDarkening", { ...edge, widthPct: v })}
								/>
								<SwitchRow
									etiqueta={t("Detect the border type")}
									ayuda={t("Leaves white-bordered, borderless and full-art cards alone")}
									valor={edge.autoDetect}
									onChange={(v) => put("edgeDarkening", { ...edge, autoDetect: v })}
								/>
								<SwitchRow
									etiqueta={t("On Scryfall cards")}
									valor={edge.applyScryfall}
									onChange={(v) => put("edgeDarkening", { ...edge, applyScryfall: v })}
								/>
								<SwitchRow
									etiqueta={t("On custom images")}
									valor={edge.applyUploads}
									onChange={(v) => put("edgeDarkening", { ...edge, applyUploads: v })}
								/>
								<SwitchRow
									etiqueta={t("On the backs")}
									valor={edge.applyBacks}
									onChange={(v) => put("edgeDarkening", { ...edge, applyBacks: v })}
								/>
							</>
						)}
					</FieldSection>

					<FieldSection
						id="exp-filas"
						titulo={t("Align rows")}
						icono={<Icon icon="lucide:rows-3" className="size-3.5" />}
						abiertaAlPrincipio={false}
					>
						<AlignRows filas={rows} />
					</FieldSection>

					<FieldSection
						id="exp-presets"
						titulo={t("Print presets")}
						icono={<Icon icon="lucide:bookmark" className="size-3.5" />}
						abiertaAlPrincipio={false}
					>
						<p className="text-[11px] text-muted-foreground">
							{t("Save every setting in this column under a name to use it in other decks.")}
						</p>
						<PrintPresets />
					</FieldSection>

					<p className="flex items-start gap-1.5 px-1 text-[10px] text-muted-foreground">
						<Icon icon="lucide:ruler" className="mt-px size-3 shrink-0" />
						{t("Print at 100% (no “fit to page”) so the measurements come out exact.")}
					</p>
				</div>
			</ScrollArea>

			<Dialog open={notice !== null} onOpenChange={(o) => !o && setNotice(null)}>
				<AdaptiveDialog compacto className="sm:max-w-md" cambiosSinGuardar={false}>
					<DialogHeader>
						<DialogTitle>{t("The PDF will be very large")}</DialogTitle>
						<DialogDescription>
							{t("About {mb} with {n} images. You can lower the quality or export anyway.", {
								mb: megabytes(notice?.estimacion.bytes ?? 0),
								n: notice?.estimacion.images ?? 0,
							})}
							{notice?.estimacion.lowMemory &&
								` ${t("Your device is low on free memory for this: the app might close.")}`}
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
							{t("Lower to JPEG 90")}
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
							{t("Lower to 300 DPI")}
						</Button>
						<Button
							size="sm"
							onClick={() => {
								const d = notice?.destino;
								setNotice(null);
								if (d) void attempt(() => exportTo(d, t))();
							}}
						>
							{t("Export anyway")}
						</Button>
					</DialogFooter>
				</AdaptiveDialog>
			</Dialog>
		</section>
	);
}
