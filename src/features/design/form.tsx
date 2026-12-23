import { useEffect, useState } from "react";
import { toast } from "sonner";
import type { ArtRef } from "@/bindings/ArtRef";
import type { CardDesign } from "@/bindings/CardDesign";
import type { Collection } from "@/bindings/Collection";
import type { DesignLang } from "@/bindings/DesignLang";
import type { EmblemChoice } from "@/bindings/EmblemChoice";
import type { FaceTexts } from "@/bindings/FaceTexts";
import type { FineTuning } from "@/bindings/FineTuning";
import type { FooterOptions } from "@/bindings/FooterOptions";
import type { FrameOptions } from "@/bindings/FrameOptions";
import type { LayoutPart } from "@/bindings/LayoutPart";
import type { LayoutSummary } from "@/bindings/LayoutSummary";
import type { PackInfo } from "@/bindings/PackInfo";
import { Row, SelectField, SliderRow, SwitchRow } from "@/components/fields";
import { Icon } from "@/components/icon";
import { useLang } from "@/components/language-provider";
import { Button } from "@/components/ui/button";
import { Input } from "@/components/ui/input";
import { Progress } from "@/components/ui/progress";
import { ScrollArea } from "@/components/ui/scroll-area";
import { Tabs, TabsContent, TabsList, TabsTrigger } from "@/components/ui/tabs";
import { ToggleGroup, ToggleGroupItem } from "@/components/ui/toggle-group";
import { byLanguage, textsFor, withLanguage } from "@/lib/by-language";
import { openForImport } from "@/lib/dialogs";
import { call } from "@/lib/ipc";
import { languageInfo } from "@/lib/languages";
import { cn } from "@/lib/utils";
import { useDeck } from "@/stores/deck-store";
import { useUi } from "@/stores/ui-store";
import { CropDialog } from "./crop-dialog";
import { useDownloadablePacks } from "./downloadable-packs";
import { FineTuningFields, hasFineTuning, NO_FINE_TUNING } from "./fine-tuning";
import { ZOOM_MAX, ZOOM_MIN } from "./framing";
import { ORIGINAL_ID, useOriginalFrames } from "./original-frames";
import { hasSettings, project, updateOnFace, withOwnSettings } from "./per-face";
import { rebuildThumbnails } from "./renumber";
import {
	chooseStyle,
	effectivePack,
	findOwnStyle,
	nameInLanguage,
	ownStylesOf,
	styleOptions,
	styleValue,
} from "./styles";
import { CARD_LAYOUTS, ORIGINAL_NAMES, PALETTES, RARITIES, rarityLetterOf } from "./texts";
import { SuggestedTranslation } from "./translation";

type DesignUpdater = (f: (d: CardDesign) => CardDesign) => void;

const EXTENSIONS = ["png", "jpg", "jpeg", "webp"];

/** A text area with the look of the house `Input`s. */
function TextArea({
	value,
	onChange,
	placeholder,
	rows = 3,
	ariaLabel,
}: {
	value: string;
	onChange: (v: string) => void;
	placeholder?: string;
	rows?: number;
	ariaLabel?: string;
}) {
	return (
		<textarea
			value={value}
			onChange={(e) => onChange(e.target.value)}
			placeholder={placeholder}
			rows={rows}
			aria-label={ariaLabel}
			className="w-full resize-y rounded-md border border-input bg-transparent px-2.5 py-1.5 text-xs shadow-xs outline-none placeholder:text-muted-foreground focus-visible:border-ring focus-visible:ring-[3px] focus-visible:ring-ring/50"
		/>
	);
}

function FieldLabel({ children }: { children: React.ReactNode }) {
	return (
		<span className="text-[10px] font-semibold tracking-wider text-muted-foreground uppercase">
			{children}
		</span>
	);
}

/** Changes the texts of a face in a language. */
function withTexts(
	d: CardDesign,
	face: number,
	lang: DesignLang,
	c: Partial<FaceTexts>,
): CardDesign {
	const faces = d.faces.map((f, i) =>
		i === face
			? { ...f, texts: withLanguage(f.texts, lang, { ...textsFor(f.texts, lang), ...c }) }
			: f,
	);
	return { ...d, faces };
}

/** Changes the type line of a face in a language (the card's one, not a design text). */
function withTypeLine(
	d: CardDesign,
	face: number,
	lang: DesignLang,
	typeValue: string,
): CardDesign {
	const faces = d.card.faces.map((f, i) =>
		i === face ? { ...f, typeLine: withLanguage(f.typeLine, lang, typeValue) } : f,
	);
	return { ...d, card: { ...d.card, faces } };
}

function withArt(d: CardDesign, face: number, art: ArtRef | undefined): CardDesign {
	return { ...d, faces: d.faces.map((f, i) => (i === face ? { ...f, art } : f)) };
}

/**
 * Cards with two printed faces: style, frame and tweaks per face. The tabs edit the design
 * projected from the chosen face (`view`, `changeView`); `perFace` is the face selector with its
 * switch and `content` wraps what cannot be touched while the face follows the card. Used by the
 * usual form and the mobile one.
 */
function perFaces({
	design,
	change,
	face,
	setFace,
	summary,
}: {
	design: CardDesign;
	change: DesignUpdater;
	face: number;
	setFace: (c: number) => void;
	summary: LayoutSummary | null;
}) {
	const separate = (summary?.printedFaces ?? 1) > 1;
	const view = separate ? project(design, face) : design;
	const changeView = separate ? updateOnFace(change, face) : change;
	const perFace = (
		<FaceSettings design={design} change={change} face={face} setFace={setFace} summary={summary} />
	);
	// A face that follows the card is not edited here: it is given its own first.
	const follows = separate && face > 0 && !hasSettings(design, face);
	const content = (c: React.ReactNode) => (
		<div className={cn("flex flex-col gap-3", follows && "pointer-events-none opacity-60")}>
			{c}
		</div>
	);
	return { view: view, changeView: changeView, perFace: perFace, content: content };
}

/** The form on the right, in tabs. */
/** On a phone the six do not fit in equal parts: each one is as wide as its text. */
const TAB_CLASSES =
	"[[data-form-factor=phone]_&]:flex-auto [[data-form-factor=phone]_&]:px-1 [[data-form-factor=phone]_&]:leading-tight [[data-form-factor=phone]_&]:whitespace-normal";

export function Form({
	design,
	change,
	face,
	setFace,
	collections,
	packs,
	summary,
	onCollection,
	own = false,
	onEditData,
}: {
	design: CardDesign;
	change: DesignUpdater;
	face: number;
	/** The part (or face) being edited: the same one the preview selects. */
	setFace: (c: number) => void;
	collections: Collection[];
	packs: PackInfo[];
	summary: LayoutSummary | null;
	/** A collection saved from here (to keep it up to date). */
	onCollection?: (c: Collection) => void;
	/** An experimental card: its data is written by hand and can be changed. */
	own?: boolean;
	onEditData?: () => void;
}) {
	const { t } = useLang();
	const { view, changeView, perFace, content } = perFaces({
		design,
		change: change,
		face: face,
		setFace: setFace,
		summary: summary,
	});
	return (
		<Tabs
			defaultValue="card"
			className="flex h-full min-h-0 flex-col gap-0"
			data-tutorial="design-form"
		>
			{/* A phone in landscape with the keyboard: only about 120 dp are left, for the field. */}
			<div className="shrink-0 border-b px-2.5 py-2 landscape:[[data-form-factor=phone][data-keyboard]_&]:hidden">
				<TabsList className="w-full [[data-form-factor=phone]_&]:h-11">
					<TabsTrigger className={TAB_CLASSES} value="card">
						{t("Card")}
					</TabsTrigger>
					<TabsTrigger className={TAB_CLASSES} value="texts">
						{t("Texts")}
					</TabsTrigger>
					<TabsTrigger className={TAB_CLASSES} value="art">
						{t("Art")}
					</TabsTrigger>
					<TabsTrigger className={TAB_CLASSES} value="frame">
						{t("Frame")}
					</TabsTrigger>
					<TabsTrigger className={TAB_CLASSES} value="footer">
						{t("Footer")}
					</TabsTrigger>
					<TabsTrigger className={TAB_CLASSES} value="settings">
						{t("Fine tuning")}
					</TabsTrigger>
				</TabsList>
			</div>
			<ScrollArea className="min-h-0 flex-1">
				<div className="p-2.5">
					<TabsContent value="card" className="flex flex-col gap-3">
						{perFace}
						{content(
							<CardTab
								design={view}
								change={changeView}
								face={face}
								collections={collections}
								packs={packs}
								summary={summary}
								own={own}
								onEditData={onEditData}
							/>,
						)}
					</TabsContent>
					<TabsContent value="texts" className="flex flex-col gap-3">
						<PartSelector design={design} face={face} setFace={setFace} summary={summary} />
						<TextsTab design={design} change={change} face={face} />
					</TabsContent>
					<TabsContent value="art" className="flex flex-col gap-3">
						<PartSelector design={design} face={face} setFace={setFace} summary={summary} />
						{summary?.ownArt === false ? (
							<div className="flex flex-col items-start gap-2 text-xs text-muted-foreground">
								<p>
									{t("This part has no art of its own: it shows part 1's, like the printed cards.")}
								</p>
								<Button size="sm" variant="outline" onClick={() => setFace(0)}>
									{t("Go to part 1")}
								</Button>
							</div>
						) : (
							<ArtTab design={design} change={change} face={face} />
						)}
					</TabsContent>
					<TabsContent value="frame" className="flex flex-col gap-3">
						{perFace}
						{content(
							<FrameTab
								design={view}
								change={changeView}
								collections={collections}
								packs={packs}
							/>,
						)}
					</TabsContent>
					<TabsContent value="footer">
						<FooterTab design={design} change={change} collections={collections} />
					</TabsContent>
					<TabsContent value="settings" className="flex flex-col gap-3">
						{perFace}
						{content(
							<SettingsTab
								design={view}
								change={changeView}
								collections={collections}
								onCollection={onCollection}
							/>,
						)}
					</TabsContent>
				</div>
			</ScrollArea>
		</Tabs>
	);
}

/**
 * Which part (or face) is edited on two-part cards: the same selector as the preview's, here next
 * to what changes (in an Aftermath card, the art of the bottom half is set with part 2).
 */
function PartSelector({
	design,
	face,
	setFace,
	summary,
}: {
	design: CardDesign;
	face: number;
	setFace: (c: number) => void;
	summary: LayoutSummary | null;
}) {
	const { t } = useLang();
	if (design.faces.length < 2) return null;
	const faces = (summary?.printedFaces ?? 1) > 1;
	return (
		<ToggleGroup
			type="single"
			size="sm"
			value={String(face)}
			onValueChange={(v) => v && setFace(Number(v))}
			className="w-full"
		>
			{design.faces.map((_, i) => (
				<ToggleGroupItem key={i} value={String(i)} className="min-w-0 flex-1 gap-1 text-xs">
					<span className="shrink-0">
						{faces ? t("Face {n}", { n: i + 1 }) : t("Part {n}", { n: i + 1 })}
					</span>
					<span className="truncate opacity-70">{design.card.faces[i]?.name}</span>
				</ToggleGroupItem>
			))}
		</ToggleGroup>
	);
}

/**
 * Cards with two printed faces: which face is edited and, on those other than the first, whether it
 * has its own style, frame, emblem and tweaks (by default, a copy of the card's) or follows those
 * of face 1.
 */
function FaceSettings({
	design,
	change,
	face,
	setFace,
	summary,
}: {
	design: CardDesign;
	change: DesignUpdater;
	face: number;
	setFace: (c: number) => void;
	summary: LayoutSummary | null;
}) {
	const { t } = useLang();
	if ((summary?.printedFaces ?? 1) < 2) return null;
	return (
		<div className="flex flex-col gap-2.5">
			<PartSelector design={design} face={face} setFace={setFace} summary={summary} />
			{face > 0 && (
				<SwitchRow
					label={t("Own style and settings for this face")}
					help={t(
						"Off, this face uses the same as face 1: style, frame, emblem and settings. On, what you change only applies to it.",
					)}
					value={hasSettings(design, face)}
					onChange={(v) => change((d) => withOwnSettings(d, face, v))}
				/>
			)}
		</div>
	);
}

// ── Card ───────────────────────────────────────────────────────────────────

/**
 * One piece of card data: label and value, inside the data grid. The label column is as wide as the
 * longest one (at most half): with a fixed width, in another language or with a wider font they
 * overlapped the value.
 */
function InfoRow({ label, children }: { label: string; children: React.ReactNode }) {
	return (
		<>
			<dt className="break-words text-muted-foreground">{label}</dt>
			<dd className="min-w-0 break-words">{children}</dd>
		</>
	);
}

/** How the engine has split the text: abilities, chapters, levels… */
function PartList({ parts }: { parts: LayoutPart[] }) {
	const { t } = useLang();
	return (
		<div className="flex flex-col gap-1.5 rounded-lg border p-2.5">
			<div className="text-[11px] font-semibold text-muted-foreground">
				{t("How the text is laid out on the card")}
			</div>
			<ol className="flex flex-col gap-1.5">
				{parts.map((p, i) => (
					<li key={i} className="flex gap-2 text-[11px] leading-snug">
						{p.mark && (
							<span className="h-fit shrink-0 rounded bg-foreground/85 px-1.5 py-px font-mono text-[10px] text-background">
								{p.mark}
							</span>
						)}
						<span className="min-w-0 flex-1">
							{p.header && <span className="block font-semibold">{p.header}</span>}
							{p.text}
						</span>
						{p.pt && (
							<span className="shrink-0 font-mono text-[10px] text-muted-foreground">{p.pt}</span>
						)}
					</li>
				))}
			</ol>
		</div>
	);
}

/** The frame style and, if it has one, its variant. */
function StyleRows({
	design,
	change,
	collections,
	packs,
}: {
	design: CardDesign;
	change: DesignUpdater;
	collections: Collection[];
	packs: PackInfo[];
}) {
	const { t, lang } = useLang();
	const pack = effectivePack(design, collections);
	const own = ownStylesOf(packs, pack);
	const value = styleValue(
		design.style,
		design.packStyle,
		packs.find((p) => p.id === pack),
	);
	const selectedPackStyle = value.startsWith("pack:") ? value.slice("pack:".length) : undefined;
	const variants = own.find((e) => e.id === selectedPackStyle)?.variants ?? [];
	const noVariant = "__carta";
	return (
		<>
			<Row stackOnMobile label={t("Style")}>
				<SelectField
					value={value}
					options={styleOptions(t, lang, own, value)}
					onChange={(v) =>
						change((d) => ({
							...d,
							...chooseStyle(v, own, d.style),
							packVariant: undefined,
						}))
					}
					width="w-48"
				/>
			</Row>
			{variants.length > 0 && (
				<Row stackOnMobile label={t("Variant")}>
					<SelectField
						value={design.packVariant ?? noVariant}
						options={[
							{ value: noVariant, label: t("From the card") },
							...variants.map((v) => ({
								value: v.id,
								label: nameInLanguage(v.names, lang, v.id),
							})),
						]}
						onChange={(v) =>
							change((d) => ({ ...d, packVariant: v === noVariant ? undefined : v }))
						}
						width="w-48"
					/>
				</Row>
			)}
		</>
	);
}

function CardTab({
	design,
	change,
	face,
	collections,
	packs,
	summary,
	own,
	onEditData,
}: {
	design: CardDesign;
	change: DesignUpdater;
	face: number;
	collections: Collection[];
	packs: PackInfo[];
	summary: LayoutSummary | null;
	own: boolean;
	onEditData?: () => void;
}) {
	const { t } = useLang();
	const designLang = useDeck((s) => s.deck?.settings.designLang ?? "es");
	const f = design.card.faces[face] ?? design.card.faces[0];
	const fr =
		f?.power != null && f.toughness != null
			? `${f.power}/${f.toughness}`
			: (f?.loyalty ?? f?.defense);
	const none = "__none";
	return (
		<div className="flex flex-col gap-3">
			<div className="flex flex-col gap-1.5 rounded-lg border bg-muted/40 p-2.5">
				{own ? (
					<div className="flex items-center gap-1.5 text-[11px] font-semibold text-muted-foreground">
						<Icon icon="game-icons:erlenmeyer" className="size-3.5" />
						<span className="flex-1">{t("Data of your experimental card")}</span>
						<Button size="xs" variant="outline" onClick={onEditData}>
							<Icon icon="lucide:pencil" />
							{t("Edit data")}
						</Button>
					</div>
				) : (
					<div className="flex items-center gap-1.5 text-[11px] font-semibold text-muted-foreground">
						<Icon icon="lucide:lock" className="size-3.5" />
						{t("Original card data (not editable)")}
					</div>
				)}
				<dl className="grid grid-cols-[fit-content(50%)_minmax(0,1fr)] gap-x-2.5 gap-y-1.5 text-xs">
					<InfoRow label={t("Original name")}>
						{design.card.faces.map((x) => x.name).join(" // ")}
					</InfoRow>
					<InfoRow label={t("Cost")}>
						<span className="font-mono">{f?.manaCost || "—"}</span>
					</InfoRow>
					<InfoRow label={t("Type")}>
						{f && byLanguage(f.typeLine, designLang)}
						{f?.typeLine.en && f.typeLine.en !== byLanguage(f.typeLine, designLang) && (
							<span className="block text-muted-foreground">{f.typeLine.en}</span>
						)}
					</InfoRow>
					{fr && <InfoRow label={t("Power/toughness")}>{fr}</InfoRow>}
					<InfoRow label={t("Rarity")}>
						{t(RARITIES[design.card.rarity] ?? design.card.rarity)}
					</InfoRow>
					{!own && (
						<InfoRow label={t("Set##edition")}>
							{design.card.set.toUpperCase()} {design.card.collectorNumber}
						</InfoRow>
					)}
					{summary && <InfoRow label={t("Layout")}>{t(CARD_LAYOUTS[summary.cardLayout])}</InfoRow>}
				</dl>
			</div>
			{summary && summary.parts.length > 0 && <PartList parts={summary.parts} />}
			<StyleRows design={design} change={change} collections={collections} packs={packs} />
			<Row stackOnMobile label={t("Collection")}>
				<SelectField
					value={design.collection ?? none}
					options={[
						{ value: none, label: t("None##feminine") },
						...collections.map((c) => ({ value: c.id, label: c.name })),
					]}
					onChange={(v) => change((d) => ({ ...d, collection: v === none ? undefined : v }))}
					width="w-48"
				/>
			</Row>
			<Button
				size="sm"
				variant="outline"
				className="self-end"
				onClick={() => useUi.getState().open({ kind: "collections" })}
			>
				{t("Manage collections…")}
			</Button>
			<SwitchRow
				label={t("Ready to print")}
				help={t(
					"Draft cards still show in the deck, but this way you know which ones you've checked.",
				)}
				value={design.status === "ready"}
				onChange={(v) => change((d) => ({ ...d, status: v ? "ready" : "draft" }))}
			/>
		</div>
	);
}

// ── Texts ──────────────────────────────────────────────────────────────────

function TextsTab({
	design,
	change,
	face,
}: {
	design: CardDesign;
	change: DesignUpdater;
	face: number;
}) {
	const { t } = useLang();
	const designLang = useDeck((s) => s.deck?.settings.designLang ?? "es");
	const texts = design.faces[face]?.texts;
	const data = design.card.faces[face];
	if (!texts || !data) return null;
	// The deck's design language and, below it, English (the original); with English, Spanish. The
	// texts of the other languages are kept all the same.
	const langs: DesignLang[] = designLang === "en" ? ["en", "es"] : [designLang, "en"];
	const languages = langs.map((lang) => ({ lang, name: languageInfo(lang).native }));
	return (
		<div className="flex flex-col gap-3">
			{languages.map(({ lang, name }) => {
				const tx = textsFor(texts, lang);
				const byHand = tx.rulesOverride !== undefined;
				return (
					<div key={lang} className="flex flex-col gap-1.5 rounded-lg border p-2.5">
						<FieldLabel>{name}</FieldLabel>
						<Input
							value={tx.name}
							onChange={(e) => change((d) => withTexts(d, face, lang, { name: e.target.value }))}
							placeholder={t("Themed name")}
							aria-label={t("Name in {language}", { language: name })}
							className="h-8 text-xs"
						/>
						{lang !== "en" && (
							<Input
								value={byLanguage(data.typeLine, lang)}
								onChange={(e) => change((d) => withTypeLine(d, face, lang, e.target.value))}
								// Empty is not allowed: the type line goes back to the original English one.
								onBlur={(e) => {
									if (!e.target.value.trim())
										change((d) => withTypeLine(d, face, lang, data.typeLine.en));
								}}
								placeholder={data.typeLine.en}
								aria-label={t("Type line in {language}", { language: name })}
								className="h-8 text-xs"
							/>
						)}
						<TextArea
							value={tx.flavor}
							onChange={(flavor) => change((d) => withTexts(d, face, lang, { flavor }))}
							placeholder={t("Flavor text (optional)")}
							ariaLabel={t("Flavor text in {language}", { language: name })}
						/>
						<div className="flex items-center justify-between">
							<span className="text-[11px] text-muted-foreground">{t("Rules text")}</span>
							{byHand ? (
								<Button
									size="xs"
									variant="ghost"
									onClick={() =>
										change((d) => withTexts(d, face, lang, { rulesOverride: undefined }))
									}
								>
									<Icon icon="lucide:rotate-ccw" />
									{t("Restore the official one")}
								</Button>
							) : (
								<Button
									size="xs"
									variant="ghost"
									onClick={() =>
										change((d) =>
											withTexts(d, face, lang, { rulesOverride: byLanguage(data.rules, lang) }),
										)
									}
								>
									{t("Write by hand")}
								</Button>
							)}
						</div>
						{byHand ? (
							<>
								<TextArea
									value={tx.rulesOverride ?? ""}
									onChange={(v) => change((d) => withTexts(d, face, lang, { rulesOverride: v }))}
									rows={5}
									ariaLabel={t("Rules in {language}", { language: name })}
								/>
								<p className="text-[11px] text-amber-700 dark:text-amber-400">
									{t("Hand-written rules: make sure they say exactly the same as the card.")}
								</p>
								<p className="text-[11px] text-muted-foreground">
									{t(
										"[[like this]] highlights words with the pack's colour (if it has one, like Balatro's); without it, they look normal.",
									)}
								</p>
							</>
						) : (
							<p className="whitespace-pre-line rounded-md bg-muted/50 px-2.5 py-1.5 text-[11px] text-muted-foreground">
								{byLanguage(data.rules, lang) || t("(no text)")}
							</p>
						)}
					</div>
				);
			})}
			<SuggestedTranslation design={design} face={face} change={change} />
			<p className="text-[11px] text-muted-foreground">
				{t(
					"In the rules, the original name is replaced by yours automatically (“If Veldanava, Dragon of Creation would be put…”).",
				)}
			</p>
			<SwitchRow
				label={t("Show the flavor text")}
				value={design.options.showFlavor}
				onChange={(v) => change((d) => ({ ...d, options: { ...d.options, showFlavor: v } }))}
			/>
		</div>
	);
}

// ── Art ────────────────────────────────────────────────────────────────────

function ArtTab({
	design,
	change,
	face,
}: {
	design: CardDesign;
	change: DesignUpdater;
	face: number;
}) {
	const { t, message } = useLang();
	const [busy, setBusy] = useState(false);
	const [crop, setCrop] = useState(false);
	const art = design.faces[face]?.art;
	const put = (a: ArtRef) => change((d) => withArt(d, face, a));
	const attempt = async (f: () => Promise<ArtRef | null>) => {
		setBusy(true);
		try {
			const a = await f();
			if (a) put(a);
		} catch (e) {
			toast.error(message(e));
		} finally {
			setBusy(false);
		}
	};
	const upload = () =>
		attempt(async () => {
			const r = await openForImport({
				multiple: false,
				filters: [{ name: t("Images"), extensions: EXTENSIONS }],
			});
			if (!r?.[0]) return null;
			const [img] = await call("blob_import_files", { paths: [r[0]] });
			return img ? call("art_from_blob", { blob: img.blob }) : null;
		});
	const paste = () =>
		attempt(async () => {
			// Rust reads the clipboard: WebKitGTK does not allow `navigator.clipboard.read()`.
			const a = await call("art_from_clipboard", {});
			if (!a) toast.info(t("There's no image on the clipboard."));
			return a;
		});
	const scryfall = () =>
		attempt(() => call("art_from_scryfall", { scryfallId: design.card.scryfallId, face: face }));
	const framing = (c: Partial<ArtRef["framing"]>) =>
		art && put({ ...art, framing: { ...art.framing, ...c } });
	const origin =
		art?.source.kind === "scryfallArtCrop"
			? t("Scryfall illustration")
			: art?.source.kind === "cardCrop"
				? t("Cropped from a card")
				: t("Uploaded image");

	return (
		<div className="flex flex-col gap-3">
			<div className="grid grid-cols-2 gap-1.5 [[data-touch]_&_button]:h-auto [[data-touch]_&_button]:py-2 [[data-touch]_&_button]:whitespace-normal">
				<Button size="sm" variant="outline" onClick={upload} disabled={busy}>
					<Icon icon="lucide:upload" />
					{t("Upload image…")}
				</Button>
				<Button size="sm" variant="outline" onClick={paste} disabled={busy}>
					<Icon icon="lucide:clipboard" />
					{t("Paste")}
				</Button>
				<Button
					size="sm"
					variant="outline"
					onClick={scryfall}
					// A token Scryfall does not have has no art there.
					disabled={busy || !design.card.scryfallId}
				>
					<Icon icon="lucide:sparkles" />
					{t("Scryfall art")}
				</Button>
				<Button size="sm" variant="outline" onClick={() => setCrop(true)} disabled={busy}>
					<Icon icon="lucide:crop" />
					{t("Crop from a card…")}
				</Button>
			</div>
			{art ? (
				<>
					<div className="flex items-center gap-2 text-[11px] text-muted-foreground">
						<Icon icon="lucide:image-plus" className="size-3.5" />
						<span className="flex-1">
							{origin} · {art.image.width}×{art.image.height}
						</span>
						<Button
							size="xs"
							variant="ghost"
							onClick={() => change((d) => withArt(d, face, undefined))}
							aria-label={t("Remove the illustration")}
						>
							<Icon icon="lucide:trash-2" />
						</Button>
					</div>
					{art.image.width < 900 && (
						<p className="text-[11px] text-amber-700 dark:text-amber-400">
							{t("This image is too small to print sharply (1200 px wide or more is better).")}
						</p>
					)}
					<SliderRow
						label={t("Zoom")}
						value={art.framing.zoom}
						min={ZOOM_MIN}
						max={ZOOM_MAX}
						step={0.01}
						suffix="×"
						onChange={(zoom) => framing({ zoom })}
					/>
					<SliderRow
						label={t("Horizontal framing")}
						value={art.framing.offsetX}
						min={-1}
						max={1}
						step={0.01}
						onChange={(offsetX) => framing({ offsetX })}
					/>
					<SliderRow
						label={t("Vertical framing")}
						value={art.framing.offsetY}
						min={-1}
						max={1}
						step={0.01}
						onChange={(offsetY) => framing({ offsetY })}
					/>
					<SliderRow
						label={t("Rotation")}
						value={art.framing.rotation}
						min={-180}
						max={180}
						step={0.5}
						suffix="°"
						onChange={(rotation) => framing({ rotation })}
					/>
					<Button
						size="sm"
						variant="ghost"
						className="self-start"
						onClick={() => framing({ zoom: 1, offsetX: 0, offsetY: 0, rotation: 0 })}
					>
						<Icon icon="lucide:rotate-ccw" />
						{t("Reset framing")}
					</Button>
				</>
			) : (
				<p className="text-xs text-muted-foreground">
					{t(
						"No illustration. Upload one, paste it, use Scryfall's or crop it from a finished card.",
					)}
				</p>
			)}
			<CropDialog
				isOpen={crop}
				onClose={() => setCrop(false)}
				onCropped={(a) => {
					put(a);
					setCrop(false);
				}}
			/>
		</div>
	);
}

// ── Frame ──────────────────────────────────────────────────────────────────

const FACTORY: FrameOptions = {
	pack: "builtin",
	color: { kind: "auto" },
	crown: "auto",
	rulesBox: { kind: "auto" },
};

/** The opacity (0–100) of an `#rrggbb[aa]` tint; without it, the usual 80 %. */
function opacityOf(hex: string): number {
	return hex.length === 9 ? Math.round((Number.parseInt(hex.slice(7, 9), 16) / 255) * 100) : 80;
}

/** The two alpha digits of an opacity (0–100). */
function alphaHex(opacity: number): string {
	return Math.round((opacity / 100) * 255)
		.toString(16)
		.padStart(2, "0");
}

export function FrameEditor({
	frame,
	onChange,
	packs,
}: {
	frame: FrameOptions;
	onChange: (m: FrameOptions) => void;
	packs: PackInfo[];
}) {
	const { t, message } = useLang();
	const palettes = PALETTES.map((p) => ({ value: p.value, label: t(p.label) }));
	const color = frame.color;
	const bounds = frame.rulesBox;
	const originals = useOriginalFrames();
	useEffect(() => {
		if (!originals.info) void originals.load();
	}, [originals.info, originals.load]);
	const hasOriginal = packs.some((p) => p.id === ORIGINAL_ID);
	const options = packs.map((p) => ({
		value: p.id,
		label: p.imported ? p.name : t("Tapete (built-in)"),
	}));
	// The original ones are always offered; if missing, choosing them downloads them.
	if (!hasOriginal) options.push({ value: ORIGINAL_ID, label: t("Original (download)") });
	// And the ones from the packs repository (Balatro), likewise.
	const downloadables = useDownloadablePacks();
	useEffect(() => {
		if (!downloadables.list) void downloadables.load();
	}, [downloadables.list, downloadables.load]);
	const toDownload = (downloadables.list ?? []).filter((d) => !packs.some((p) => p.id === d.id));
	for (const d of toDownload) {
		options.push({ value: d.id, label: t("{name} (download)", { name: d.name }) });
	}
	const choosePack = (pack: string) => {
		if (toDownload.some((d) => d.id === pack)) {
			downloadables
				.download(pack)
				.then(() => onChange({ ...frame, pack }))
				.catch((e) => toast.error(message(e)));
			return;
		}
		if (pack !== ORIGINAL_ID || hasOriginal) return onChange({ ...frame, pack });
		originals
			.download()
			.then(() => onChange({ ...frame, pack }))
			.catch((e) => toast.error(message(e)));
	};
	return (
		<div className="flex flex-col gap-2.5">
			<Row stackOnMobile label={t("Frame pack")}>
				<SelectField value={frame.pack} options={options} onChange={choosePack} width="w-52" />
			</Row>
			{downloadables.progress && (
				<div className="flex flex-col gap-1.5">
					<Progress
						value={
							(downloadables.progress.doneCount * 100) / Math.max(1, downloadables.progress.total)
						}
					/>
					<span className="text-[11px] text-muted-foreground">
						{t("Downloading the pack: {done} of {total}", {
							done: downloadables.progress.doneCount,
							total: downloadables.progress.total,
						})}
					</span>
				</div>
			)}
			{originals.progress ? (
				<div className="flex flex-col gap-1.5">
					<Progress
						value={(originals.progress.doneCount * 100) / Math.max(1, originals.progress.total)}
					/>
					<span className="text-[11px] text-muted-foreground">
						{t("Downloading the original frames: {done} of {total}", {
							done: originals.progress.doneCount,
							total: originals.progress.total,
						})}
					</span>
				</div>
			) : (
				frame.pack === ORIGINAL_ID && (
					<p className="text-[11px] text-muted-foreground">
						{t(
							"Card Conjurer image frames for the Borderless, Extended and Classic styles; the full-art basic land style uses the built-in one.",
						)}
					</p>
				)
			)}
			<Row
				stackOnMobile
				label={t("Frame colour")}
				help={t("Automatic: one colour, its own; two colours, a gradient; three or more, gold.")}
			>
				<SelectField
					value={color.kind}
					options={[
						{ value: "auto", label: t("Automatic") },
						{ value: "palette", label: t("One colour") },
						{ value: "gradient", label: t("Gradient") },
						{ value: "custom", label: t("Custom") },
					]}
					onChange={(k) =>
						onChange({
							...frame,
							color:
								k === "palette"
									? { kind: "palette", palette: "gold" }
									: k === "gradient"
										? { kind: "gradient", a: "G", b: "U" }
										: k === "custom"
											? { kind: "custom", hex: "#7a4fd0" }
											: { kind: "auto" },
						})
					}
					width="w-44"
				/>
			</Row>
			{color.kind === "palette" && (
				<Row stackOnMobile label={t("Palette")}>
					<SelectField
						value={color.palette}
						options={palettes}
						onChange={(palette) => onChange({ ...frame, color: { kind: "palette", palette } })}
						width="w-44"
					/>
				</Row>
			)}
			{color.kind === "gradient" && (
				<>
					<Row stackOnMobile label={t("From")}>
						<SelectField
							value={color.a}
							options={palettes}
							onChange={(a) => onChange({ ...frame, color: { ...color, a } })}
							width="w-44"
						/>
					</Row>
					<Row stackOnMobile label={t("To")}>
						<SelectField
							value={color.b}
							options={palettes}
							onChange={(b) => onChange({ ...frame, color: { ...color, b } })}
							width="w-44"
						/>
					</Row>
				</>
			)}
			{color.kind === "custom" && (
				<Row stackOnMobile label={t("Colour")}>
					<input
						type="color"
						value={color.hex}
						onChange={(e) => onChange({ ...frame, color: { kind: "custom", hex: e.target.value } })}
						aria-label={t("Colour")}
						className="h-7 w-12 cursor-pointer rounded border bg-transparent [[data-touch]_&]:h-11 [[data-touch]_&]:w-16"
					/>
				</Row>
			)}
			<Row
				stackOnMobile
				label={t("Legendary crown")}
				help={t("Automatic: only in the borderless style and on legendary cards.")}
			>
				<SelectField
					value={frame.crown}
					options={[
						{ value: "auto", label: t("Automatic##feminine") },
						{ value: "on", label: t("Always") },
						{ value: "off", label: t("Never") },
					]}
					onChange={(crown) => onChange({ ...frame, crown })}
					width="w-44"
				/>
			</Row>
			<Row
				stackOnMobile
				label={t("Rules box")}
				help={t("Automatic: tinted with the card's colour.")}
			>
				<SelectField
					value={frame.rulesBox.kind}
					options={[
						{ value: "auto", label: t("Automatic##feminine") },
						{ value: "dark", label: t("Dark##shade") },
						{ value: "light", label: t("Light##shade") },
						{ value: "tint", label: t("Other tint") },
					]}
					onChange={(k) =>
						onChange({
							...frame,
							rulesBox: k === "tint" ? { kind: "tint", hex: "#2e2412" } : { kind: k },
						})
					}
					width="w-44"
				/>
			</Row>
			{bounds.kind === "tint" && (
				<>
					<Row stackOnMobile label={t("Tint")}>
						<input
							type="color"
							value={bounds.hex.slice(0, 7)}
							onChange={(e) =>
								onChange({
									...frame,
									rulesBox: { kind: "tint", hex: e.target.value + bounds.hex.slice(7) },
								})
							}
							aria-label={t("Tint")}
							className="h-7 w-12 cursor-pointer rounded border bg-transparent [[data-touch]_&]:h-11 [[data-touch]_&]:w-16"
						/>
					</Row>
					<SliderRow
						label={t("Tint opacity")}
						value={opacityOf(bounds.hex)}
						min={0}
						max={100}
						step={5}
						suffix="%"
						onChange={(v) =>
							onChange({
								...frame,
								rulesBox: { kind: "tint", hex: bounds.hex.slice(0, 7) + alphaHex(v) },
							})
						}
					/>
				</>
			)}
		</div>
	);
}

/**
 * The card's frame: its own or its collection's. `propio` says which one is edited and `marco` is
 * the one that shows.
 */
function frameOf(design: CardDesign, collections: Collection[]) {
	const col = collections.find((c) => c.id === design.collection);
	return { col, own: design.frame !== undefined, frame: design.frame ?? col?.frame ?? FACTORY };
}

/**
 * “Own frame for this card” and, below it, the frame editor (disabled while the collection's one is
 * used).
 */
function EditableFrame({
	design,
	change,
	collections,
	packs,
}: {
	design: CardDesign;
	change: DesignUpdater;
	collections: Collection[];
	packs: PackInfo[];
}) {
	const { t } = useLang();
	const { own, frame } = frameOf(design, collections);
	return (
		<>
			<SwitchRow
				label={t("Own frame for this card")}
				help={t("Off, it uses the collection's: changing it there changes all its cards.")}
				value={own}
				onChange={(v) => change((d) => ({ ...d, frame: v ? { ...frame } : undefined }))}
			/>
			<div className={cn(!own && "pointer-events-none opacity-60")}>
				<FrameEditor
					frame={frame}
					onChange={(m) =>
						change((d) => ({
							...d,
							frame: m,
							// A custom style the new pack does not have: back to the built-in one.
							packStyle:
								d.packStyle && findOwnStyle(ownStylesOf(packs, m.pack), d.packStyle)
									? d.packStyle
									: undefined,
						}))
					}
					packs={packs}
				/>
			</div>
		</>
	);
}

function FrameTab({
	design,
	change,
	collections,
	packs,
}: {
	design: CardDesign;
	change: DesignUpdater;
	collections: Collection[];
	packs: PackInfo[];
}) {
	const { t, message } = useLang();
	const { col } = frameOf(design, collections);
	const emblem = design.emblem;
	const uploadEmblem = async () => {
		try {
			const r = await openForImport({
				multiple: false,
				filters: [{ name: t("Images"), extensions: ["png", "webp", "jpg", "jpeg"] }],
			});
			if (!r?.[0]) return;
			const [img] = await call("blob_import_files", { paths: [r[0]] });
			if (img) change((d) => ({ ...d, emblem: { kind: "own", image: img } }));
		} catch (e) {
			toast.error(message(e));
		}
	};
	const setEmblemType = (e: EmblemChoice["kind"]) => {
		if (e === "own") void uploadEmblem();
		else change((d) => ({ ...d, emblem: { kind: e } as EmblemChoice }));
	};
	return (
		<div className="flex flex-col gap-3">
			<EditableFrame design={design} change={change} collections={collections} packs={packs} />
			<div className="h-px bg-border" />
			<Row
				stackOnMobile
				label={t("Emblem")}
				help={t(
					"The ornament to the right of the type line: the collection's, so all cards match.",
				)}
			>
				<SelectField
					value={emblem.kind}
					options={[
						{ value: "inherit", label: t("The collection's") },
						{ value: "none", label: t("None") },
						{ value: "own", label: t("Own one…") },
					]}
					onChange={setEmblemType}
					width="w-44"
				/>
			</Row>
			{emblem.kind === "own" && (
				<Button size="sm" variant="outline" className="self-end" onClick={uploadEmblem}>
					<Icon icon="lucide:upload" />
					{t("Change emblem…")}
				</Button>
			)}
			<SwitchRow
				label={t("Own title squeeze")}
				help={t(
					"How much the title and type line are condensed: always (the minimum) and at most before the text gets smaller (the limit).",
				)}
				value={design.options.titleSqueezeMin !== undefined}
				onChange={(v) =>
					change((d) => ({
						...d,
						options: {
							...d.options,
							titleSqueezeMin: v ? (col?.titleSqueezeMin ?? 0.65) : undefined,
							titleSqueezeBase: v ? (col?.titleSqueezeBase ?? 1) : undefined,
						},
					}))
				}
			/>
			{design.options.titleSqueezeMin !== undefined && (
				<>
					<SliderRow
						label={t("Squeeze down to")}
						value={Math.round(design.options.titleSqueezeMin * 100)}
						min={55}
						max={75}
						suffix="%"
						onChange={(v) =>
							change((d) => ({
								...d,
								options: {
									...d.options,
									titleSqueezeMin: v / 100,
									titleSqueezeBase: Math.max(d.options.titleSqueezeBase ?? 1, v / 100),
								},
							}))
						}
					/>
					<SliderRow
						label={t("Always condense at least")}
						value={Math.round((design.options.titleSqueezeBase ?? 1) * 100)}
						min={Math.round(design.options.titleSqueezeMin * 100)}
						max={100}
						suffix="%"
						onChange={(v) =>
							change((d) => ({ ...d, options: { ...d.options, titleSqueezeBase: v / 100 } }))
						}
					/>
				</>
			)}
		</div>
	);
}

// ── Fine tuning ────────────────────────────────────────────────────────────

function SettingsTab({
	design,
	change,
	collections,
	onCollection,
}: {
	design: CardDesign;
	change: DesignUpdater;
	collections: Collection[];
	onCollection?: (c: Collection) => void;
}) {
	const { t, message } = useLang();
	const col = collections.find((c) => c.id === design.collection);
	const own = design.options.fineTuning;
	const put = (fineTuning: FineTuning | undefined) =>
		change((d) => ({ ...d, options: { ...d.options, fineTuning } }));
	const [saving, setSaving] = useState(false);
	// This card's tweaks become its collection's (and the card stops having its own: it follows the
	// collection).
	const moveToCollection = async () => {
		if (!col || !own) return;
		setSaving(true);
		try {
			const saved = await call("collection_save", {
				collection: { ...col, fineTuning: hasFineTuning(own) ? own : undefined },
			});
			onCollection?.(saved);
			put(undefined);
			void rebuildThumbnails();
			useUi.getState().announce(t("Fine tuning saved to the collection"));
		} catch (e) {
			toast.error(message(e));
		} finally {
			setSaving(false);
		}
	};
	return (
		<div className="flex flex-col gap-2.5">
			<SwitchRow
				label={t("Custom fine tuning for this card")}
				help={
					col
						? t("Without it, the card uses its collection's («{c}»).", { c: col.name })
						: t("Without it, the card follows the frame's defaults.")
				}
				value={own !== undefined}
				onChange={(v) => put(v ? (col?.fineTuning ?? NO_FINE_TUNING) : undefined)}
			/>
			{own !== undefined ? (
				<>
					<FineTuningFields value={own} onChange={put} />
					{col && (
						<Button
							size="sm"
							variant="outline"
							className="self-start"
							disabled={saving}
							onClick={moveToCollection}
						>
							<Icon icon="lucide:save" />
							{t("Use this fine tuning for the whole «{c}» collection", { c: col.name })}
						</Button>
					)}
				</>
			) : (
				<p className="text-[11px] text-muted-foreground">
					{t("To move every card in a collection at once, adjust it in «Collections».")}
				</p>
			)}
		</div>
	);
}

// ── Footer ─────────────────────────────────────────────────────────────────

function TextField({
	label,
	value,
	fallback,
	onChange,
}: {
	label: string;
	value: string | undefined;
	fallback?: string;
	onChange: (v: string | undefined) => void;
}) {
	// Applied while typing (the card is repainted in real time); empty means “the collection's”,
	// which shows in gray.
	return (
		<Row stackOnMobile label={label}>
			<Input
				value={value ?? ""}
				placeholder={fallback}
				onChange={(e) => onChange(e.target.value.trim() ? e.target.value : undefined)}
				aria-label={label}
				className="h-7 w-44 text-xs"
			/>
		</Row>
	);
}

function FooterTab({
	design,
	change,
	collections,
}: {
	design: CardDesign;
	change: DesignUpdater;
	collections: Collection[];
}) {
	const { t } = useLang();
	const col = collections.find((c) => c.id === design.collection);
	const footer = design.footer;
	const put = (c: Partial<FooterOptions>) =>
		change((d) => ({ ...d, footer: { ...d.footer, ...c } }));
	return (
		<div className="flex flex-col gap-2.5">
			<Row
				stackOnMobile
				label={t("Collector number")}
				help={t(
					"Set automatically from the deck order (“Renumber”); if you type one, yours stays.",
				)}
			>
				<Input
					value={footer.number}
					onChange={(e) => put({ number: e.target.value, numberManual: true })}
					aria-label={t("Collector number")}
					className="h-7 w-44 text-xs"
				/>
			</Row>
			{footer.numberManual && (
				<Button
					size="xs"
					variant="ghost"
					className="self-end"
					onClick={() => put({ numberManual: false })}
				>
					{t("Number automatically again")}
				</Button>
			)}
			<TextField
				label={t("Rarity (letter)")}
				value={footer.rarity}
				fallback={col?.rarityLetter ?? rarityLetterOf(design.card.rarity)}
				onChange={(rarity) => put({ rarity })}
			/>
			<TextField
				label={t("Set code")}
				value={footer.setCode}
				fallback={col?.setCode || design.card.set.toUpperCase()}
				onChange={(setCode) => put({ setCode })}
			/>
			<TextField
				label={t("Artist")}
				value={footer.artist}
				fallback={col?.artist ?? design.card.artist ?? undefined}
				onChange={(artist) => put({ artist })}
			/>
			<TextField
				label={t("Credits")}
				value={footer.credit}
				fallback={col?.credit ?? undefined}
				onChange={(credit) => put({ credit })}
			/>
			<TextField
				label={t("Universe")}
				value={footer.universe}
				fallback={col?.universe ?? undefined}
				onChange={(universe) => put({ universe })}
			/>
			<TextField
				label={t("Year")}
				value={footer.year}
				fallback={col?.year ?? undefined}
				onChange={(year) => put({ year })}
			/>
			<Row stackOnMobile label={t("Original name")}>
				<SelectField
					value={design.options.originalName}
					options={ORIGINAL_NAMES.map((o) => ({ value: o.value, label: t(o.label) }))}
					onChange={(originalName) =>
						change((d) => ({ ...d, options: { ...d.options, originalName } }))
					}
					width="w-52"
				/>
			</Row>
			<p className="text-[11px] text-muted-foreground">
				{t(
					"Anything left empty comes from the collection; the footer layout is changed in the collection.",
				)}
			</p>
		</div>
	);
}
