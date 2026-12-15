import { useState } from "react";
import { toast } from "sonner";
import type { BleedMode } from "@/bindings/BleedMode";
import type { Duplex } from "@/bindings/Duplex";
import type { EdgeMode } from "@/bindings/EdgeMode";
import type { ExportEstimate } from "@/bindings/ExportEstimate";
import type { PaperFormat } from "@/bindings/PaperFormat";
import type { PrintSettings } from "@/bindings/PrintSettings";
import type { Quality } from "@/bindings/Quality";
import type { SealPosition } from "@/bindings/SealPosition";
import type { SealStyle } from "@/bindings/SealStyle";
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
	sleeve: { widthMm: 65, heightMm: 90 },
};

/**
 * **Right panel**: everything that decides how the paper comes out. Each change goes to the deck
 * (saved with it and undone with Ctrl+Z) and the preview is recomputed.
 */
export function ExportPanel() {
	const { t, message } = useLang();
	const mobile = useFormFactor().size === "phone";
	const s = useDeck((st) => st.deck?.settings);
	// With no cards there is nothing to print (empty slots do not count).
	const empty = useDeck((st) => !st.deck?.cards.some((c) => c.source.kind !== "blank"));
	const setSettings = useDeck((st) => st.setSettings);
	const rows = usePlan((st) => st.plan?.grid.rows ?? 3);
	const hasLargeCards = usePlan((st) => !!st.plan?.bigGrid);
	const job = useJob((st) => st.current);
	const [notice, setNotice] = useState<{ destination: string; estimate: ExportEstimate } | null>(
		null,
	);
	if (!s) return <section className="h-full" />;

	const put = <K extends keyof PrintSettings>(k: K, v: PrintSettings[K]) =>
		setSettings((a) => ({ ...a, [k]: v }));
	const attempt = (f: () => Promise<unknown>) => () => {
		f().catch((e) => toast.error(message(e)));
	};

	const exporting = job?.kind === "export";
	const runExport = attempt(async () => {
		const destination = await askDestination(t);
		if (!destination) return;
		const deck = useDeck.getState().deck;
		if (!deck) return;
		const estimate = await call("export_estimate", { deck });
		if (needsWarning(estimate)) {
			setNotice({ destination: destination, estimate: estimate });
			return;
		}
		await exportTo(destination, t);
	});

	const papers: SelectOption<PaperFormat>[] = [
		{ value: "A3", label: "A3", group: "DIN / ISO" },
		{ value: "A4", label: "A4", group: "DIN / ISO" },
		{ value: "A5", label: "A5", group: "DIN / ISO" },
		{ value: "Letter", label: "Letter", group: t("US") },
		{ value: "Legal", label: "Legal", group: t("US") },
		{ value: "Tabloid", label: "Tabloid", group: t("US") },
		{ value: "Photo4x6", label: "4×6″", group: t("Photo") },
		{ value: "Photo5x7", label: "5×7″", group: t("Photo") },
		{ value: "Photo8x10", label: "8×10″", group: t("Photo") },
		{ value: "Photo8x12", label: "8×12″", group: t("Photo") },
	];
	const duplex: SelectOption<Duplex>[] = [
		{ value: "off", label: t("Single-sided") },
		{ value: "longEdge", label: t("Duplex, long edge") },
	];
	const modes: SelectOption<EdgeMode>[] = [
		{ value: "contrastEdges", label: t("Contrast") },
		{ value: "solidBlack", label: t("Solid black") },
		{ value: "threshold", label: t("Threshold") },
	];
	const bleedModes: SelectOption<BleedMode>[] = [
		{ value: "clamp", label: t("Repeat the edge") },
		{ value: "mirror", label: t("Mirrored") },
	];
	const sizeClass =
		s.cardSize.widthMm === 65 ? "sleeve" : s.cardSize.widthMm === 63.5 ? "poker" : "mtg";
	const edge = s.edgeDarkening;
	const guides = s.cutGuides;
	// The Tapete seal: only how it looks (it always goes; `tapete_core::seal::SealStyle`).
	const seal = s.seal;
	const putSeal = (c: Partial<SealStyle>) => put("seal", { ...seal, ...c });
	const sealPositions: SelectOption<SealPosition>[] = [
		{ value: "auto", label: t("Automatic") },
		{ value: "bottomLeft", label: t("Bottom left"), group: t("Bottom") },
		{ value: "bottomCenter", label: t("Bottom centre"), group: t("Bottom") },
		{ value: "bottomRight", label: t("Bottom right"), group: t("Bottom") },
		{ value: "topLeft", label: t("Top left"), group: t("Top") },
		{ value: "topCenter", label: t("Top centre"), group: t("Top") },
		{ value: "topRight", label: t("Top right"), group: t("Top") },
		{ value: "left", label: t("Left side (vertical)"), group: t("Sides") },
		{ value: "right", label: t("Right side (vertical)"), group: t("Sides") },
	];

	return (
		<section className="flex h-full min-h-0 flex-col [&_[data-slot=button]]:text-xs [&_button[data-slot=tooltip-trigger]]:text-xs">
			<div className="flex flex-col gap-2 border-b p-2.5" data-tutorial="export-button">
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
							<span className="flex-1 truncate">{job.phase}</span>
							{job.total > 0 && (
								<span className="font-mono text-[11px] text-muted-foreground">
									{job.doneCount}/{job.total}
								</span>
							)}
						</div>
						<Progress value={job.total ? (job.doneCount / job.total) * 100 : 0} className="h-1.5" />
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
							className="[[data-touch]_&]:min-w-0 [[data-touch]_&]:flex-1"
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
						<ExportMenu disabled={job !== null} />
					</div>
				)}
			</div>

			<ScrollArea className="min-h-0 flex-1">
				<div className="flex flex-col gap-2.5 p-2.5" data-tutorial="export-settings">
					<FieldSection
						id="exp-pdf"
						title={t("PDF")}
						icon={<Icon icon="lucide:file-output" className="size-3.5" />}
					>
						<Row label={t("Quality")}>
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
										className="h-7 px-2 text-[11px] [[data-touch]_&]:h-11"
									>
										{q.slice(3)}
									</ToggleGroupItem>
								))}
							</ToggleGroup>
						</Row>
						<Row label={t("Images")}>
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
									className="h-7 px-2 text-[11px] [[data-touch]_&]:h-11"
								>
									JPEG
								</ToggleGroupItem>
								<ToggleGroupItem value="png" className="h-7 px-2 text-[11px] [[data-touch]_&]:h-11">
									PNG
								</ToggleGroupItem>
							</ToggleGroup>
						</Row>
						<Row
							label={t("Language of designed cards")}
							help={t(
								"The language designed cards (PROXY) come out in, in the PDF and the preview. Images are left as they are.",
							)}
						>
							<LanguagePicker
								value={s.designLang}
								onChange={(l) => void setDesignLanguage(l, t, message)}
								width="w-40"
								ariaLabel={t("Language of designed cards")}
							/>
						</Row>
						{s.encoding.format === "jpeg" && (
							<SliderRow
								label={t("JPEG quality")}
								value={s.encoding.jpegQuality}
								min={60}
								max={100}
								onChange={(v) => put("encoding", { ...s.encoding, jpegQuality: v })}
							/>
						)}
						<Row label={t("Split every")} help={t("One PDF every N sheets. Empty: a single file.")}>
							<NumberField
								value={s.splitEvery}
								onChange={(v) => put("splitEvery", v === null || v < 1 ? null : Math.round(v))}
								min={1}
								max={500}
								step={1}
								suffix={t("sheets")}
								width="w-28"
								emptyIsNull
								placeholder="—"
							/>
						</Row>
					</FieldSection>

					<FieldSection
						id="exp-duplex"
						title={t("Double-sided")}
						icon={<Icon icon="lucide:layers" className="size-3.5" />}
					>
						<Row label={t("Printing")}>
							<SelectField
								value={s.duplex}
								options={duplex}
								onChange={(v) => put("duplex", v)}
								width="w-44"
							/>
						</Row>
						<SwitchRow
							label={t("Interleaved DFC pairs")}
							help={t("Both faces of each double-faced card, in consecutive slots")}
							value={s.interleaveDfc}
							onChange={(v) => put("interleaveDfc", v)}
						/>
						{hasLargeCards && (
							<SwitchRow
								label={t("Deck back on large cards")}
								help={t(
									"Planes, schemes and Vanguard go on their own sheets at the end. Off, their back is left blank.",
								)}
								value={s.bigCardsBack}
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
						title={t("Page")}
						icon={<Icon icon="lucide:printer" className="size-3.5" />}
					>
						<Row label={t("Paper")}>
							<SelectField
								value={s.paper}
								options={papers}
								onChange={(v) => put("paper", v)}
								width="w-28"
							/>
						</Row>
						<SwitchRow
							label={t("Landscape")}
							value={s.landscape}
							onChange={(v) => put("landscape", v)}
						/>
						<Row
							label={t("Card size")}
							help={t(
								"65 × 90 mm fills a sleeve exactly: like 1 mm of bleed, but with the whole image at that size instead of a repeated edge.",
							)}
						>
							<SelectField
								value={sizeClass}
								options={[
									{ value: "mtg", label: "63 × 88 mm" },
									{ value: "poker", label: "63,5 × 88,9 mm" },
									{ value: "sleeve", label: "65 × 90 mm" },
								]}
								onChange={(v) => put("cardSize", SIZES[v])}
								width="w-36"
							/>
						</Row>
						<Row label={t("Minimum margin")}>
							<NumberField
								value={s.minMarginMm}
								onChange={(v) => put("minMarginMm", v ?? 0)}
								min={0}
								max={40}
								suffix="mm"
							/>
						</Row>
					</FieldSection>

					<FieldSection
						id="exp-sangrado"
						title={t("Gap and bleed")}
						icon={<Icon icon="lucide:crop" className="size-3.5" />}
					>
						<Row label={t("Gap")} help={t("Space between cards")}>
							<NumberField
								value={s.gapMm}
								onChange={(v) => put("gapMm", v ?? 0)}
								min={0}
								max={20}
								suffix="mm"
							/>
						</Row>
						<Row
							label={t("Bleed")}
							help={t(
								"Extra image beyond the cut so no white edges show. Between cards it's limited to half the gap.",
							)}
						>
							<NumberField
								value={s.bleedMm}
								onChange={(v) => put("bleedMm", v ?? 0)}
								min={0}
								max={5}
								suffix="mm"
							/>
						</Row>
						<Row label={t("Bleed fill")}>
							<SelectField
								value={s.bleedMode}
								options={bleedModes}
								onChange={(v) => put("bleedMode", v)}
							/>
						</Row>
						<SwitchRow
							label={t("Fill corners")}
							help={t(
								"Paints the rounded corners (transparent or light) of the images with the border colour, so no white triangles show when bleeding or trimming. Off, they stay the colour of the paper.",
							)}
							value={s.fillCorners}
							onChange={(v) => put("fillCorners", v)}
						/>
						<SwitchRow
							label={t("Bleed on backs")}
							value={s.bleedOnBacks}
							onChange={(v) => put("bleedOnBacks", v)}
						/>
					</FieldSection>

					<FieldSection
						id="exp-guias"
						title={t("Cut guides")}
						icon={<Icon icon="lucide:scissors" className="size-3.5" />}
					>
						<SwitchRow
							label={t("Draw guides")}
							value={guides.enabled}
							onChange={(v) => put("cutGuides", { ...guides, enabled: v })}
						/>
						{guides.enabled && (
							<>
								<Row label={t("Colour")}>
									<input
										type="color"
										value={guides.color}
										onChange={(e) => put("cutGuides", { ...guides, color: e.target.value })}
										aria-label={t("Colour")}
										className="h-7 w-12 cursor-pointer rounded-md border bg-transparent p-0.5 [[data-touch]_&]:h-11"
									/>
								</Row>
								<Row label={t("Thickness")}>
									<NumberField
										value={guides.widthPx}
										onChange={(v) => put("cutGuides", { ...guides, widthPx: v ?? 0.5 })}
										min={0.1}
										max={5}
										suffix="px"
									/>
								</Row>
								<Row label={t("Distance from the edge")}>
									<NumberField
										value={guides.offsetMm}
										onChange={(v) => put("cutGuides", { ...guides, offsetMm: v ?? 0 })}
										min={0}
										max={20}
										suffix="mm"
									/>
								</Row>
								<SliderRow
									label={t("Length")}
									value={guides.lengthMm}
									min={1}
									max={30}
									step={0.5}
									suffix=" mm"
									onChange={(v) => put("cutGuides", { ...guides, lengthMm: v })}
								/>
							</>
						)}
					</FieldSection>

					<FieldSection
						id="exp-sello"
						title={t("Tapete seal")}
						icon={<Icon icon="lucide:stamp" className="size-3.5" />}
						openAtStart={false}
					>
						<p className="text-[11px] text-muted-foreground">
							{t(
								"Everything printed or exported carries “Tapete · Not for sale”. Here you only choose how it looks.",
							)}
						</p>
						<Row
							label={t("Position")}
							help={t(
								"Automatic looks for a free spot at the bottom of each card. On the sides it goes vertical.",
							)}
						>
							<SelectField
								value={seal.position}
								options={sealPositions}
								onChange={(v) => putSeal({ position: v })}
								width="w-44"
							/>
						</Row>
						<SliderRow
							label={t("Size##seal")}
							value={seal.size}
							min={80}
							max={150}
							step={5}
							suffix=" %"
							onChange={(v) => putSeal({ size: v })}
						/>
						<Row label={t("Weight")}>
							<ToggleGroup
								type="single"
								variant="outline"
								size="sm"
								value={seal.weight}
								onValueChange={(v) => (v === "normal" || v === "thin") && putSeal({ weight: v })}
							>
								<ToggleGroupItem
									value="normal"
									className="h-7 px-2 text-[11px] [[data-touch]_&]:h-11"
								>
									{t("Normal##weight")}
								</ToggleGroupItem>
								<ToggleGroupItem
									value="thin"
									className="h-7 px-2 text-[11px] [[data-touch]_&]:h-11"
								>
									{t("Thin")}
								</ToggleGroupItem>
							</ToggleGroup>
						</Row>
						<SwitchRow
							label={t("Always on a dark band")}
							help={t("Off, it only goes on the band when the background underneath isn't plain.")}
							value={seal.pill}
							onChange={(v) => putSeal({ pill: v })}
						/>
					</FieldSection>

					<FieldSection
						id="exp-bordes"
						title={t("Darken edges")}
						icon={<Icon icon="lucide:contrast" className="size-3.5" />}
						openAtStart={false}
					>
						<SwitchRow
							label={t("Darken light edges")}
							help={t("For old scans whose black border looks grey")}
							value={edge.enabled}
							onChange={(v) => put("edgeDarkening", { ...edge, enabled: v })}
						/>
						{edge.enabled && (
							<>
								<Row label={t("Mode")}>
									<SelectField
										value={edge.mode}
										options={modes}
										onChange={(v) => put("edgeDarkening", { ...edge, mode: v })}
									/>
								</Row>
								<SliderRow
									label={t("Amount")}
									value={edge.amount}
									min={0}
									max={100}
									suffix=" %"
									onChange={(v) => put("edgeDarkening", { ...edge, amount: v })}
								/>
								<SliderRow
									label={t("Band width")}
									value={edge.widthPct}
									min={1}
									max={20}
									step={0.5}
									suffix=" %"
									onChange={(v) => put("edgeDarkening", { ...edge, widthPct: v })}
								/>
								<SwitchRow
									label={t("Detect the border type")}
									help={t("Leaves white-bordered, borderless and full-art cards alone")}
									value={edge.autoDetect}
									onChange={(v) => put("edgeDarkening", { ...edge, autoDetect: v })}
								/>
								<SwitchRow
									label={t("On Scryfall cards")}
									value={edge.applyScryfall}
									onChange={(v) => put("edgeDarkening", { ...edge, applyScryfall: v })}
								/>
								<SwitchRow
									label={t("On custom images")}
									value={edge.applyUploads}
									onChange={(v) => put("edgeDarkening", { ...edge, applyUploads: v })}
								/>
								<SwitchRow
									label={t("On the backs")}
									value={edge.applyBacks}
									onChange={(v) => put("edgeDarkening", { ...edge, applyBacks: v })}
								/>
							</>
						)}
					</FieldSection>

					<FieldSection
						id="exp-filas"
						title={t("Align rows")}
						icon={<Icon icon="lucide:rows-3" className="size-3.5" />}
						openAtStart={false}
					>
						<AlignRows rows={rows} />
					</FieldSection>

					<FieldSection
						id="exp-presets"
						title={t("Print presets")}
						icon={<Icon icon="lucide:bookmark" className="size-3.5" />}
						openAtStart={false}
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
				<AdaptiveDialog compact className="sm:max-w-md" unsavedChanges={false}>
					<DialogHeader>
						<DialogTitle>{t("The PDF will be very large")}</DialogTitle>
						<DialogDescription>
							{t("About {mb} with {n} images. You can lower the quality or export anyway.", {
								mb: megabytes(notice?.estimate.bytes ?? 0),
								n: notice?.estimate.images ?? 0,
							})}
							{notice?.estimate.lowMemory &&
								` ${t("Your device is low on free memory for this: the app might close.")}`}
						</DialogDescription>
					</DialogHeader>
					<DialogFooter className="sm:flex-wrap">
						<Button
							size="sm"
							variant="outline"
							onClick={() => {
								const d = notice?.destination;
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
								const d = notice?.destination;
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
								const d = notice?.destination;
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
