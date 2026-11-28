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
	nameInLanguage,
	ownStylesOf,
	styleOptions,
	styleValue,
} from "./styles";
import { CARD_LAYOUTS, ORIGINAL_NAMES, PALETTES, RARITIES, rarityLetterOf } from "./texts";
import { SuggestedTranslation } from "./translation";

type DesignUpdater = (f: (d: CardDesign) => CardDesign) => void;

const EXTENSIONS = ["png", "jpg", "jpeg", "webp"];

/** Un área de texto con el aspecto de los `Input` de la casa. */
function TextArea({
	valor: value,
	onChange,
	placeholder,
	filas: rows = 3,
	ariaLabel,
}: {
	valor: string;
	onChange: (v: string) => void;
	placeholder?: string;
	filas?: number;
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

/** Cambia los textos de una cara en un idioma. */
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

/** Cambia la línea de tipo de una cara en un idioma (la de la carta, no un texto del diseño). */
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
 * Las cartas de dos caras impresas: estilo, marco y ajustes por cara. Las
 * pestañas editan el diseño proyectado de la cara que se elige (`vista`,
 * `cambiarVista`); `porCara` es el selector de cara con su interruptor y
 * `contenido` envuelve lo que no se puede tocar mientras la cara sigue a la
 * carta. Lo usan el formulario de siempre y el del móvil.
 */
function perFaces({
	design,
	cambiar: change,
	cara: face,
	setCara: setFace,
	resumen: summary,
}: {
	design: CardDesign;
	cambiar: DesignUpdater;
	cara: number;
	setCara: (c: number) => void;
	resumen: LayoutSummary | null;
}) {
	const separate = (summary?.carasImpresas ?? 1) > 1;
	const view = separate ? project(design, face) : design;
	const changeView = separate ? updateOnFace(change, face) : change;
	const perFace = (
		<FaceSettings
			design={design}
			cambiar={change}
			cara={face}
			setCara={setFace}
			resumen={summary}
		/>
	);
	// Una cara que sigue a la carta no se edita aquí: se le dan antes los suyos.
	const follows = separate && face > 0 && !hasSettings(design, face);
	const content = (c: React.ReactNode) => (
		<div className={cn("flex flex-col gap-3", follows && "pointer-events-none opacity-60")}>
			{c}
		</div>
	);
	return { vista: view, cambiarVista: changeView, porCara: perFace, contenido: content };
}

/** El formulario de la derecha, en pestañas. */
/** En un teléfono las seis no caben a partes iguales: cada una mide lo que su texto. */
const TAB_CLASSES =
	"[[data-formato=movil]_&]:flex-auto [[data-formato=movil]_&]:px-1 [[data-formato=movil]_&]:leading-tight [[data-formato=movil]_&]:whitespace-normal";

export function Form({
	design,
	cambiar: change,
	cara: face,
	setCara: setFace,
	colecciones: collections,
	packs,
	resumen: summary,
	onColeccion: onCollection,
}: {
	design: CardDesign;
	cambiar: DesignUpdater;
	cara: number;
	/** La parte (o cara) que se edita: la misma que elige la vista previa. */
	setCara: (c: number) => void;
	colecciones: Collection[];
	packs: PackInfo[];
	resumen: LayoutSummary | null;
	/** Una colección guardada desde aquí (para tenerla al día). */
	onColeccion?: (c: Collection) => void;
}) {
	const { t } = useLang();
	const {
		vista: view,
		cambiarVista: changeView,
		porCara: perFace,
		contenido: content,
	} = perFaces({
		design,
		cambiar: change,
		cara: face,
		setCara: setFace,
		resumen: summary,
	});
	return (
		<Tabs
			defaultValue="carta"
			className="flex h-full min-h-0 flex-col gap-0"
			data-tutorial="disenar-formulario"
		>
			{/* Un teléfono de lado con el teclado: solo quedan unos 120 dp, para el campo. */}
			<div className="shrink-0 border-b px-2.5 py-2 landscape:[[data-formato=movil][data-teclado]_&]:hidden">
				<TabsList className="w-full [[data-formato=movil]_&]:h-11">
					<TabsTrigger className={TAB_CLASSES} value="carta">
						{t("Carta")}
					</TabsTrigger>
					<TabsTrigger className={TAB_CLASSES} value="textos">
						{t("Textos")}
					</TabsTrigger>
					<TabsTrigger className={TAB_CLASSES} value="arte">
						{t("Arte")}
					</TabsTrigger>
					<TabsTrigger className={TAB_CLASSES} value="marco">
						{t("Marco")}
					</TabsTrigger>
					<TabsTrigger className={TAB_CLASSES} value="pie">
						{t("Pie")}
					</TabsTrigger>
					<TabsTrigger className={TAB_CLASSES} value="ajustes">
						{t("Ajustes finos")}
					</TabsTrigger>
				</TabsList>
			</div>
			<ScrollArea className="min-h-0 flex-1">
				<div className="p-2.5">
					<TabsContent value="carta" className="flex flex-col gap-3">
						{perFace}
						{content(
							<CardTab
								design={view}
								cambiar={changeView}
								cara={face}
								colecciones={collections}
								packs={packs}
								resumen={summary}
							/>,
						)}
					</TabsContent>
					<TabsContent value="textos" className="flex flex-col gap-3">
						<PartSelector design={design} cara={face} setCara={setFace} resumen={summary} />
						<TextsTab design={design} cambiar={change} cara={face} />
					</TabsContent>
					<TabsContent value="arte" className="flex flex-col gap-3">
						<PartSelector design={design} cara={face} setCara={setFace} resumen={summary} />
						{summary?.artePropio === false ? (
							<div className="flex flex-col items-start gap-2 text-xs text-muted-foreground">
								<p>
									{t(
										"Esta parte no lleva ilustración propia: enseña la de la parte 1, como las cartas impresas.",
									)}
								</p>
								<Button size="sm" variant="outline" onClick={() => setFace(0)}>
									{t("Ir a la parte 1")}
								</Button>
							</div>
						) : (
							<ArtTab design={design} cambiar={change} cara={face} />
						)}
					</TabsContent>
					<TabsContent value="marco" className="flex flex-col gap-3">
						{perFace}
						{content(
							<FrameTab
								design={view}
								cambiar={changeView}
								colecciones={collections}
								packs={packs}
							/>,
						)}
					</TabsContent>
					<TabsContent value="pie">
						<FooterTab design={design} cambiar={change} colecciones={collections} />
					</TabsContent>
					<TabsContent value="ajustes" className="flex flex-col gap-3">
						{perFace}
						{content(
							<SettingsTab
								design={view}
								cambiar={changeView}
								colecciones={collections}
								onColeccion={onCollection}
							/>,
						)}
					</TabsContent>
				</div>
			</ScrollArea>
		</Tabs>
	);
}

/**
 * Qué parte (o cara) se edita en las cartas de dos: el mismo selector que el
 * de la vista previa, aquí al lado de lo que cambia (en una Secuela, la
 * ilustración de la mitad de abajo se pone con la parte 2).
 */
function PartSelector({
	design,
	cara: face,
	setCara: setFace,
	resumen: summary,
}: {
	design: CardDesign;
	cara: number;
	setCara: (c: number) => void;
	resumen: LayoutSummary | null;
}) {
	const { t } = useLang();
	if (design.faces.length < 2) return null;
	const faces = (summary?.carasImpresas ?? 1) > 1;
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
						{faces ? t("Cara {n}", { n: i + 1 }) : t("Parte {n}", { n: i + 1 })}
					</span>
					<span className="truncate opacity-70">{design.card.faces[i]?.name}</span>
				</ToggleGroupItem>
			))}
		</ToggleGroup>
	);
}

/**
 * Las cartas de dos caras impresas: qué cara se edita y, en las que no son la
 * primera, si lleva su propio estilo, marco, emblema y ajustes (de partida,
 * una copia de los de la carta) o sigue los de la cara 1.
 */
function FaceSettings({
	design,
	cambiar: change,
	cara: face,
	setCara: setFace,
	resumen: summary,
}: {
	design: CardDesign;
	cambiar: DesignUpdater;
	cara: number;
	setCara: (c: number) => void;
	resumen: LayoutSummary | null;
}) {
	const { t } = useLang();
	if ((summary?.carasImpresas ?? 1) < 2) return null;
	return (
		<div className="flex flex-col gap-2.5">
			<PartSelector design={design} cara={face} setCara={setFace} resumen={summary} />
			{face > 0 && (
				<SwitchRow
					etiqueta={t("Estilo y ajustes propios de esta cara")}
					ayuda={t(
						"Apagado, esta cara usa lo mismo que la cara 1: el estilo, el marco, el emblema y los ajustes. Encendido, lo que cambies solo vale para ella.",
					)}
					valor={hasSettings(design, face)}
					onChange={(v) => change((d) => withOwnSettings(d, face, v))}
				/>
			)}
		</div>
	);
}

// ── Carta ──────────────────────────────────────────────────────────────────

/**
 * Un dato de la carta: etiqueta y valor, dentro de la rejilla de `Datos`. La
 * columna de las etiquetas mide lo que la más larga (como mucho la mitad):
 * con un ancho fijo, en otro idioma o con una letra más ancha se montaban
 * sobre el valor.
 */
function InfoRow({ etiqueta: label, children }: { etiqueta: string; children: React.ReactNode }) {
	return (
		<>
			<dt className="break-words text-muted-foreground">{label}</dt>
			<dd className="min-w-0 break-words">{children}</dd>
		</>
	);
}

/** Cómo ha partido el motor el texto: habilidades, capítulos, niveles… */
function PartList({ partes: parts }: { partes: LayoutPart[] }) {
	const { t } = useLang();
	return (
		<div className="flex flex-col gap-1.5 rounded-lg border p-2.5">
			<div className="text-[11px] font-semibold text-muted-foreground">
				{t("Cómo se reparte el texto en la carta")}
			</div>
			<ol className="flex flex-col gap-1.5">
				{parts.map((p, i) => (
					<li key={i} className="flex gap-2 text-[11px] leading-snug">
						{p.marca && (
							<span className="h-fit shrink-0 rounded bg-foreground/85 px-1.5 py-px font-mono text-[10px] text-background">
								{p.marca}
							</span>
						)}
						<span className="min-w-0 flex-1">
							{p.cabecera && <span className="block font-semibold">{p.cabecera}</span>}
							{p.texto}
						</span>
						{p.fr && (
							<span className="shrink-0 font-mono text-[10px] text-muted-foreground">{p.fr}</span>
						)}
					</li>
				))}
			</ol>
		</div>
	);
}

/** El estilo del marco y, si lo tiene, su variante. */
function StyleRows({
	design,
	cambiar: change,
	colecciones: collections,
	packs,
}: {
	design: CardDesign;
	cambiar: DesignUpdater;
	colecciones: Collection[];
	packs: PackInfo[];
}) {
	const { t, lang } = useLang();
	const pack = effectivePack(design, collections);
	const own = ownStylesOf(packs, pack);
	const value = styleValue(
		design.style,
		design.estiloPack,
		packs.find((p) => p.id === pack),
	);
	const selectedPackStyle = value.startsWith("pack:") ? value.slice("pack:".length) : undefined;
	const variants = own.find((e) => e.id === selectedPackStyle)?.variantes ?? [];
	const noVariant = "__carta";
	return (
		<>
			<Row apilarEnMovil etiqueta={t("Estilo")}>
				<SelectField
					valor={value}
					opciones={styleOptions(t, lang, own, value)}
					onChange={(v) =>
						change((d) => ({
							...d,
							...chooseStyle(v, own, d.style),
							variantePack: undefined,
						}))
					}
					ancho="w-48"
				/>
			</Row>
			{variants.length > 0 && (
				<Row apilarEnMovil etiqueta={t("Variante")}>
					<SelectField
						valor={design.variantePack ?? noVariant}
						opciones={[
							{ valor: noVariant, etiqueta: t("Según la carta") },
							...variants.map((v) => ({
								valor: v.id,
								etiqueta: nameInLanguage(v.nombres, lang, v.id),
							})),
						]}
						onChange={(v) =>
							change((d) => ({ ...d, variantePack: v === noVariant ? undefined : v }))
						}
						ancho="w-48"
					/>
				</Row>
			)}
		</>
	);
}

function CardTab({
	design,
	cambiar: change,
	cara: face,
	colecciones: collections,
	packs,
	resumen: summary,
}: {
	design: CardDesign;
	cambiar: DesignUpdater;
	cara: number;
	colecciones: Collection[];
	packs: PackInfo[];
	resumen: LayoutSummary | null;
}) {
	const { t } = useLang();
	const designLang = useDeck((s) => s.deck?.settings.designLang ?? "es");
	const f = design.card.faces[face] ?? design.card.faces[0];
	const fr =
		f?.power != null && f.toughness != null
			? `${f.power}/${f.toughness}`
			: (f?.loyalty ?? f?.defense);
	const none = "__ninguna";
	return (
		<div className="flex flex-col gap-3">
			<div className="flex flex-col gap-1.5 rounded-lg border bg-muted/40 p-2.5">
				<div className="flex items-center gap-1.5 text-[11px] font-semibold text-muted-foreground">
					<Icon icon="lucide:lock" className="size-3.5" />
					{t("Datos de la carta original (no se tocan)")}
				</div>
				<dl className="grid grid-cols-[fit-content(50%)_minmax(0,1fr)] gap-x-2.5 gap-y-1.5 text-xs">
					<InfoRow etiqueta={t("Nombre original")}>
						{design.card.faces.map((x) => x.name).join(" // ")}
					</InfoRow>
					<InfoRow etiqueta={t("Coste")}>
						<span className="font-mono">{f?.manaCost || "—"}</span>
					</InfoRow>
					<InfoRow etiqueta={t("Tipo")}>
						{f && byLanguage(f.typeLine, designLang)}
						{f?.typeLine.en && f.typeLine.en !== byLanguage(f.typeLine, designLang) && (
							<span className="block text-muted-foreground">{f.typeLine.en}</span>
						)}
					</InfoRow>
					{fr && <InfoRow etiqueta={t("Fuerza/resistencia")}>{fr}</InfoRow>}
					<InfoRow etiqueta={t("Rareza")}>
						{t(RARITIES[design.card.rarity] ?? design.card.rarity)}
					</InfoRow>
					<InfoRow etiqueta={t("Edición")}>
						{design.card.set.toUpperCase()} {design.card.collectorNumber}
					</InfoRow>
					{summary && (
						<InfoRow etiqueta={t("Maquetación")}>{t(CARD_LAYOUTS[summary.maquetacion])}</InfoRow>
					)}
				</dl>
			</div>
			{summary && summary.partes.length > 0 && <PartList partes={summary.partes} />}
			<StyleRows design={design} cambiar={change} colecciones={collections} packs={packs} />
			<Row apilarEnMovil etiqueta={t("Colección")}>
				<SelectField
					valor={design.collection ?? none}
					opciones={[
						{ valor: none, etiqueta: t("Ninguna") },
						...collections.map((c) => ({ valor: c.id, etiqueta: c.name })),
					]}
					onChange={(v) => change((d) => ({ ...d, collection: v === none ? undefined : v }))}
					ancho="w-48"
				/>
			</Row>
			<Button
				size="sm"
				variant="outline"
				className="self-end"
				onClick={() => useUi.getState().abrir({ tipo: "colecciones" })}
			>
				{t("Gestionar colecciones…")}
			</Button>
			<SwitchRow
				etiqueta={t("Lista para imprimir")}
				ayuda={t("Las cartas en borrador se ven en el deck, pero así sabes cuáles has revisado.")}
				valor={design.status === "ready"}
				onChange={(v) => change((d) => ({ ...d, status: v ? "ready" : "draft" }))}
			/>
		</div>
	);
}

// ── Textos ─────────────────────────────────────────────────────────────────

function TextsTab({
	design,
	cambiar: change,
	cara: face,
}: {
	design: CardDesign;
	cambiar: DesignUpdater;
	cara: number;
}) {
	const { t } = useLang();
	const designLang = useDeck((s) => s.deck?.settings.designLang ?? "es");
	const texts = design.faces[face]?.texts;
	const data = design.card.faces[face];
	if (!texts || !data) return null;
	// El idioma de diseño del deck y, debajo, el inglés (el original); con el
	// inglés, el español. Los textos de los demás idiomas se guardan igual.
	const langs: DesignLang[] = designLang === "en" ? ["en", "es"] : [designLang, "en"];
	const languages = langs.map((lang) => ({ lang, nombre: languageInfo(lang).nativo }));
	return (
		<div className="flex flex-col gap-3">
			{languages.map(({ lang, nombre: name }) => {
				const tx = textsFor(texts, lang);
				const byHand = tx.rulesOverride !== undefined;
				return (
					<div key={lang} className="flex flex-col gap-1.5 rounded-lg border p-2.5">
						<FieldLabel>{name}</FieldLabel>
						<Input
							value={tx.name}
							onChange={(e) => change((d) => withTexts(d, face, lang, { name: e.target.value }))}
							placeholder={t("Nombre temático")}
							aria-label={t("Nombre en {idioma}", { idioma: name })}
							className="h-8 text-xs"
						/>
						{lang !== "en" && (
							<Input
								value={byLanguage(data.typeLine, lang)}
								onChange={(e) => change((d) => withTypeLine(d, face, lang, e.target.value))}
								// Vacío no vale: la línea de tipo vuelve a la original en inglés.
								onBlur={(e) => {
									if (!e.target.value.trim())
										change((d) => withTypeLine(d, face, lang, data.typeLine.en));
								}}
								placeholder={data.typeLine.en}
								aria-label={t("Línea de tipo en {idioma}", { idioma: name })}
								className="h-8 text-xs"
							/>
						)}
						<TextArea
							valor={tx.flavor}
							onChange={(flavor) => change((d) => withTexts(d, face, lang, { flavor }))}
							placeholder={t("Texto de ambientación (opcional)")}
							ariaLabel={t("Ambientación en {idioma}", { idioma: name })}
						/>
						<div className="flex items-center justify-between">
							<span className="text-[11px] text-muted-foreground">{t("Texto de reglas")}</span>
							{byHand ? (
								<Button
									size="xs"
									variant="ghost"
									onClick={() =>
										change((d) => withTexts(d, face, lang, { rulesOverride: undefined }))
									}
								>
									<Icon icon="lucide:rotate-ccw" />
									{t("Restaurar el oficial")}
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
									{t("Escribir a mano")}
								</Button>
							)}
						</div>
						{byHand ? (
							<>
								<TextArea
									valor={tx.rulesOverride ?? ""}
									onChange={(v) => change((d) => withTexts(d, face, lang, { rulesOverride: v }))}
									filas={5}
									ariaLabel={t("Reglas en {idioma}", { idioma: name })}
								/>
								<p className="text-[11px] text-amber-700 dark:text-amber-400">
									{t("Reglas escritas a mano: cuida que digan exactamente lo mismo que la carta.")}
								</p>
								<p className="text-[11px] text-muted-foreground">
									{t(
										"[[así]] resalta unas palabras con el color del pack (si lo trae, como el de Balatro); sin él, salen normales.",
									)}
								</p>
							</>
						) : (
							<p className="whitespace-pre-line rounded-md bg-muted/50 px-2.5 py-1.5 text-[11px] text-muted-foreground">
								{byLanguage(data.rules, lang) || t("(sin texto)")}
							</p>
						)}
					</div>
				);
			})}
			<SuggestedTranslation design={design} cara={face} cambiar={change} />
			<p className="text-[11px] text-muted-foreground">
				{t(
					"En las reglas, el nombre original se cambia solo por el tuyo («Si Veldanava, Dragón de la Creación fuera a ir…»).",
				)}
			</p>
			<SwitchRow
				etiqueta={t("Poner el texto de ambientación")}
				valor={design.options.showFlavor}
				onChange={(v) => change((d) => ({ ...d, options: { ...d.options, showFlavor: v } }))}
			/>
		</div>
	);
}

// ── Arte ───────────────────────────────────────────────────────────────────

function ArtTab({
	design,
	cambiar: change,
	cara: face,
}: {
	design: CardDesign;
	cambiar: DesignUpdater;
	cara: number;
}) {
	const { t, mensaje: message } = useLang();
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
				filters: [{ name: t("Imágenes"), extensions: EXTENSIONS }],
			});
			if (!r?.[0]) return null;
			const [img] = await call("blob_import_files", { paths: [r[0]] });
			return img ? call("art_from_blob", { blob: img.blob }) : null;
		});
	const paste = () =>
		attempt(async () => {
			// El portapapeles lo lee Rust: WebKitGTK no deja usar `navigator.clipboard.read()`.
			const a = await call("art_from_clipboard", {});
			if (!a) toast.info(t("No hay ninguna imagen en el portapapeles."));
			return a;
		});
	const scryfall = () =>
		attempt(() => call("art_from_scryfall", { scryfallId: design.card.scryfallId, face: face }));
	const framing = (c: Partial<ArtRef["framing"]>) =>
		art && put({ ...art, framing: { ...art.framing, ...c } });
	const origin =
		art?.source.kind === "scryfallArtCrop"
			? t("Ilustración de Scryfall")
			: art?.source.kind === "cardCrop"
				? t("Recortada de una carta")
				: t("Imagen subida");

	return (
		<div className="flex flex-col gap-3">
			<div className="grid grid-cols-2 gap-1.5 [[data-tactil]_&_button]:h-auto [[data-tactil]_&_button]:py-2 [[data-tactil]_&_button]:whitespace-normal">
				<Button size="sm" variant="outline" onClick={upload} disabled={busy}>
					<Icon icon="lucide:upload" />
					{t("Subir imagen…")}
				</Button>
				<Button size="sm" variant="outline" onClick={paste} disabled={busy}>
					<Icon icon="lucide:clipboard" />
					{t("Pegar")}
				</Button>
				<Button
					size="sm"
					variant="outline"
					onClick={scryfall}
					// Una ficha que Scryfall no tiene no tiene arte allí.
					disabled={busy || !design.card.scryfallId}
				>
					<Icon icon="lucide:sparkles" />
					{t("Arte de Scryfall")}
				</Button>
				<Button size="sm" variant="outline" onClick={() => setCrop(true)} disabled={busy}>
					<Icon icon="lucide:crop" />
					{t("Recortar de una carta…")}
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
							aria-label={t("Quitar la ilustración")}
						>
							<Icon icon="lucide:trash-2" />
						</Button>
					</div>
					{art.image.width < 900 && (
						<p className="text-[11px] text-amber-700 dark:text-amber-400">
							{t(
								"Esta imagen es pequeña para imprimir con nitidez (mejor 1200 px de ancho o más).",
							)}
						</p>
					)}
					<SliderRow
						etiqueta={t("Zoom")}
						valor={art.framing.zoom}
						min={ZOOM_MIN}
						max={ZOOM_MAX}
						paso={0.01}
						sufijo="×"
						onChange={(zoom) => framing({ zoom })}
					/>
					<SliderRow
						etiqueta={t("Encuadre horizontal")}
						valor={art.framing.offsetX}
						min={-1}
						max={1}
						paso={0.01}
						onChange={(offsetX) => framing({ offsetX })}
					/>
					<SliderRow
						etiqueta={t("Encuadre vertical")}
						valor={art.framing.offsetY}
						min={-1}
						max={1}
						paso={0.01}
						onChange={(offsetY) => framing({ offsetY })}
					/>
					<SliderRow
						etiqueta={t("Giro")}
						valor={art.framing.rotation}
						min={-180}
						max={180}
						paso={0.5}
						sufijo="°"
						onChange={(rotation) => framing({ rotation })}
					/>
					<Button
						size="sm"
						variant="ghost"
						className="self-start"
						onClick={() => framing({ zoom: 1, offsetX: 0, offsetY: 0, rotation: 0 })}
					>
						<Icon icon="lucide:rotate-ccw" />
						{t("Encuadre inicial")}
					</Button>
				</>
			) : (
				<p className="text-xs text-muted-foreground">
					{t(
						"Sin ilustración. Sube una, pégala, usa la de Scryfall o recórtala de una carta ya hecha.",
					)}
				</p>
			)}
			<CropDialog
				abierto={crop}
				onCerrar={() => setCrop(false)}
				onRecortado={(a) => {
					put(a);
					setCrop(false);
				}}
			/>
		</div>
	);
}

// ── Marco ──────────────────────────────────────────────────────────────────

const FACTORY: FrameOptions = {
	pack: "builtin",
	color: { kind: "auto" },
	crown: "auto",
	rulesBox: { kind: "auto" },
};

/** La opacidad (0–100) de un tinte `#rrggbb[aa]`; sin ella, el 80 % de siempre. */
function opacityOf(hex: string): number {
	return hex.length === 9 ? Math.round((Number.parseInt(hex.slice(7, 9), 16) / 255) * 100) : 80;
}

/** Los dos dígitos del alfa de una opacidad (0–100). */
function alphaHex(opacity: number): string {
	return Math.round((opacity / 100) * 255)
		.toString(16)
		.padStart(2, "0");
}

export function FrameEditor({
	marco: frame,
	onChange,
	packs,
}: {
	marco: FrameOptions;
	onChange: (m: FrameOptions) => void;
	packs: PackInfo[];
}) {
	const { t, mensaje: message } = useLang();
	const palettes = PALETTES.map((p) => ({ valor: p.valor, etiqueta: t(p.etiqueta) }));
	const color = frame.color;
	const bounds = frame.rulesBox;
	const originals = useOriginalFrames();
	useEffect(() => {
		if (!originals.info) void originals.cargar();
	}, [originals.info, originals.cargar]);
	const hasOriginal = packs.some((p) => p.id === ORIGINAL_ID);
	const options = packs.map((p) => ({
		valor: p.id,
		etiqueta: p.importado ? p.nombre : t("Tapete (de la casa)"),
	}));
	// Los originales se ofrecen siempre; si no están, elegirlos los descarga.
	if (!hasOriginal) options.push({ valor: ORIGINAL_ID, etiqueta: t("Original (descargar)") });
	// Y los del repositorio de packs (Balatro), igual.
	const downloadables = useDownloadablePacks();
	useEffect(() => {
		if (!downloadables.lista) void downloadables.cargar();
	}, [downloadables.lista, downloadables.cargar]);
	const toDownload = (downloadables.lista ?? []).filter((d) => !packs.some((p) => p.id === d.id));
	for (const d of toDownload) {
		options.push({ valor: d.id, etiqueta: t("{nombre} (descargar)", { nombre: d.nombre }) });
	}
	const choosePack = (pack: string) => {
		if (toDownload.some((d) => d.id === pack)) {
			downloadables
				.descargar(pack)
				.then(() => onChange({ ...frame, pack }))
				.catch((e) => toast.error(message(e)));
			return;
		}
		if (pack !== ORIGINAL_ID || hasOriginal) return onChange({ ...frame, pack });
		originals
			.descargar()
			.then(() => onChange({ ...frame, pack }))
			.catch((e) => toast.error(message(e)));
	};
	return (
		<div className="flex flex-col gap-2.5">
			<Row apilarEnMovil etiqueta={t("Pack de marcos")}>
				<SelectField valor={frame.pack} opciones={options} onChange={choosePack} ancho="w-52" />
			</Row>
			{downloadables.progreso && (
				<div className="flex flex-col gap-1.5">
					<Progress
						value={
							(downloadables.progreso.hechas * 100) / Math.max(1, downloadables.progreso.total)
						}
					/>
					<span className="text-[11px] text-muted-foreground">
						{t("Descargando el pack: {hechas} de {total}", {
							hechas: downloadables.progreso.hechas,
							total: downloadables.progreso.total,
						})}
					</span>
				</div>
			)}
			{originals.progreso ? (
				<div className="flex flex-col gap-1.5">
					<Progress
						value={(originals.progreso.hechas * 100) / Math.max(1, originals.progreso.total)}
					/>
					<span className="text-[11px] text-muted-foreground">
						{t("Descargando los marcos originales: {hechas} de {total}", {
							hechas: originals.progreso.hechas,
							total: originals.progreso.total,
						})}
					</span>
				</div>
			) : (
				frame.pack === ORIGINAL_ID && (
					<p className="text-[11px] text-muted-foreground">
						{t(
							"Marcos de imagen de Card Conjurer para los estilos Despejado, Extendido y Clásico; el paisaje usa el de la casa.",
						)}
					</p>
				)
			)}
			<Row
				apilarEnMovil
				etiqueta={t("Color del marco")}
				ayuda={t("Automático: un color, el suyo; dos colores, degradado; tres o más, oro.")}
			>
				<SelectField
					valor={color.kind}
					opciones={[
						{ valor: "auto", etiqueta: t("Automático") },
						{ valor: "palette", etiqueta: t("Un color") },
						{ valor: "gradient", etiqueta: t("Degradado") },
						{ valor: "custom", etiqueta: t("Personalizado") },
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
					ancho="w-44"
				/>
			</Row>
			{color.kind === "palette" && (
				<Row apilarEnMovil etiqueta={t("Paleta")}>
					<SelectField
						valor={color.palette}
						opciones={palettes}
						onChange={(palette) => onChange({ ...frame, color: { kind: "palette", palette } })}
						ancho="w-44"
					/>
				</Row>
			)}
			{color.kind === "gradient" && (
				<>
					<Row apilarEnMovil etiqueta={t("De")}>
						<SelectField
							valor={color.a}
							opciones={palettes}
							onChange={(a) => onChange({ ...frame, color: { ...color, a } })}
							ancho="w-44"
						/>
					</Row>
					<Row apilarEnMovil etiqueta={t("A")}>
						<SelectField
							valor={color.b}
							opciones={palettes}
							onChange={(b) => onChange({ ...frame, color: { ...color, b } })}
							ancho="w-44"
						/>
					</Row>
				</>
			)}
			{color.kind === "custom" && (
				<Row apilarEnMovil etiqueta={t("Color")}>
					<input
						type="color"
						value={color.hex}
						onChange={(e) => onChange({ ...frame, color: { kind: "custom", hex: e.target.value } })}
						aria-label={t("Color")}
						className="h-7 w-12 cursor-pointer rounded border bg-transparent [[data-tactil]_&]:h-11 [[data-tactil]_&]:w-16"
					/>
				</Row>
			)}
			<Row
				apilarEnMovil
				etiqueta={t("Corona de legendaria")}
				ayuda={t("Automática: solo en el estilo despejado y en las legendarias.")}
			>
				<SelectField
					valor={frame.crown}
					opciones={[
						{ valor: "auto", etiqueta: t("Automática") },
						{ valor: "on", etiqueta: t("Siempre") },
						{ valor: "off", etiqueta: t("Nunca") },
					]}
					onChange={(crown) => onChange({ ...frame, crown })}
					ancho="w-44"
				/>
			</Row>
			<Row
				apilarEnMovil
				etiqueta={t("Caja de reglas")}
				ayuda={t("Automática: teñida del color de la carta.")}
			>
				<SelectField
					valor={frame.rulesBox.kind}
					opciones={[
						{ valor: "auto", etiqueta: t("Automática") },
						{ valor: "dark", etiqueta: t("Oscura") },
						{ valor: "light", etiqueta: t("Clara") },
						{ valor: "tint", etiqueta: t("Otro tinte") },
					]}
					onChange={(k) =>
						onChange({
							...frame,
							rulesBox: k === "tint" ? { kind: "tint", hex: "#2e2412" } : { kind: k },
						})
					}
					ancho="w-44"
				/>
			</Row>
			{bounds.kind === "tint" && (
				<>
					<Row apilarEnMovil etiqueta={t("Tinte")}>
						<input
							type="color"
							value={bounds.hex.slice(0, 7)}
							onChange={(e) =>
								onChange({
									...frame,
									rulesBox: { kind: "tint", hex: e.target.value + bounds.hex.slice(7) },
								})
							}
							aria-label={t("Tinte")}
							className="h-7 w-12 cursor-pointer rounded border bg-transparent [[data-tactil]_&]:h-11 [[data-tactil]_&]:w-16"
						/>
					</Row>
					<SliderRow
						etiqueta={t("Opacidad del tinte")}
						valor={opacityOf(bounds.hex)}
						min={0}
						max={100}
						paso={5}
						sufijo="%"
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
 * El marco de la carta: el propio o el de su colección. `propio` dice cuál se
 * edita y `marco` es el que se ve.
 */
function frameOf(design: CardDesign, collections: Collection[]) {
	const col = collections.find((c) => c.id === design.collection);
	return { col, propio: design.frame !== undefined, marco: design.frame ?? col?.frame ?? FACTORY };
}

/**
 * «Marco propio para esta carta» y, debajo, el editor del marco (apagado
 * mientras se usa el de la colección).
 */
function EditableFrame({
	design,
	cambiar: change,
	colecciones: collections,
	packs,
}: {
	design: CardDesign;
	cambiar: DesignUpdater;
	colecciones: Collection[];
	packs: PackInfo[];
}) {
	const { t } = useLang();
	const { propio: own, marco: frame } = frameOf(design, collections);
	return (
		<>
			<SwitchRow
				etiqueta={t("Marco propio para esta carta")}
				ayuda={t("Apagado, usa el de la colección: cambiarlo allí cambia todas sus cartas.")}
				valor={own}
				onChange={(v) => change((d) => ({ ...d, frame: v ? { ...frame } : undefined }))}
			/>
			<div className={cn(!own && "pointer-events-none opacity-60")}>
				<FrameEditor
					marco={frame}
					onChange={(m) =>
						change((d) => ({
							...d,
							frame: m,
							// Un estilo propio que el pack nuevo no tiene: al de serie.
							estiloPack: ownStylesOf(packs, m.pack).some((e) => e.id === d.estiloPack)
								? d.estiloPack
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
	cambiar: change,
	colecciones: collections,
	packs,
}: {
	design: CardDesign;
	cambiar: DesignUpdater;
	colecciones: Collection[];
	packs: PackInfo[];
}) {
	const { t, mensaje: message } = useLang();
	const { col } = frameOf(design, collections);
	const emblem = design.emblem;
	const uploadEmblem = async () => {
		try {
			const r = await openForImport({
				multiple: false,
				filters: [{ name: t("Imágenes"), extensions: ["png", "webp", "jpg", "jpeg"] }],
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
			<EditableFrame design={design} cambiar={change} colecciones={collections} packs={packs} />
			<div className="h-px bg-border" />
			<Row
				apilarEnMovil
				etiqueta={t("Emblema")}
				ayuda={t(
					"El adorno a la derecha de la línea de tipo: el de la colección para que todas las cartas vayan iguales.",
				)}
			>
				<SelectField
					valor={emblem.kind}
					opciones={[
						{ valor: "inherit", etiqueta: t("El de la colección") },
						{ valor: "none", etiqueta: t("Ninguno") },
						{ valor: "own", etiqueta: t("Uno propio…") },
					]}
					onChange={setEmblemType}
					ancho="w-44"
				/>
			</Row>
			{emblem.kind === "own" && (
				<Button size="sm" variant="outline" className="self-end" onClick={uploadEmblem}>
					<Icon icon="lucide:upload" />
					{t("Cambiar emblema…")}
				</Button>
			)}
			<SwitchRow
				etiqueta={t("Estrechado del título propio")}
				ayuda={t(
					"Cuánto se estrechan el título y el tipo: siempre (el mínimo) y como mucho antes de reducir la letra (el límite).",
				)}
				valor={design.options.titleSqueezeMin !== undefined}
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
						etiqueta={t("Estrechar hasta")}
						valor={Math.round(design.options.titleSqueezeMin * 100)}
						min={55}
						max={75}
						sufijo="%"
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
						etiqueta={t("Estrechar siempre al menos")}
						valor={Math.round((design.options.titleSqueezeBase ?? 1) * 100)}
						min={Math.round(design.options.titleSqueezeMin * 100)}
						max={100}
						sufijo="%"
						onChange={(v) =>
							change((d) => ({ ...d, options: { ...d.options, titleSqueezeBase: v / 100 } }))
						}
					/>
				</>
			)}
		</div>
	);
}

// ── Ajustes finos ──────────────────────────────────────────────────────────

function SettingsTab({
	design,
	cambiar: change,
	colecciones: collections,
	onColeccion: onCollection,
}: {
	design: CardDesign;
	cambiar: DesignUpdater;
	colecciones: Collection[];
	onColeccion?: (c: Collection) => void;
}) {
	const { t, mensaje: message } = useLang();
	const col = collections.find((c) => c.id === design.collection);
	const own = design.options.fineTuning;
	const put = (fineTuning: FineTuning | undefined) =>
		change((d) => ({ ...d, options: { ...d.options, fineTuning } }));
	const [saving, setSaving] = useState(false);
	// Los ajustes de esta carta pasan a ser los de su colección (y la carta
	// deja de llevar los suyos: sigue a la colección).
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
			useUi.getState().anunciar(t("Ajustes guardados en la colección"));
		} catch (e) {
			toast.error(message(e));
		} finally {
			setSaving(false);
		}
	};
	return (
		<div className="flex flex-col gap-2.5">
			<SwitchRow
				etiqueta={t("Ajustes propios para esta carta")}
				ayuda={
					col
						? t("Sin ellos, la carta usa los de su colección («{c}»).", { c: col.name })
						: t("Sin ellos, la carta va como viene en el marco.")
				}
				valor={own !== undefined}
				onChange={(v) => put(v ? (col?.fineTuning ?? NO_FINE_TUNING) : undefined)}
			/>
			{own !== undefined ? (
				<>
					<FineTuningFields valor={own} onChange={put} />
					{col && (
						<Button
							size="sm"
							variant="outline"
							className="self-start"
							disabled={saving}
							onClick={moveToCollection}
						>
							<Icon icon="lucide:save" />
							{t("Usar estos ajustes en toda la colección «{c}»", { c: col.name })}
						</Button>
					)}
				</>
			) : (
				<p className="text-[11px] text-muted-foreground">
					{t("Para mover a la vez todas las cartas de una colección, ajústalo en «Colecciones».")}
				</p>
			)}
		</div>
	);
}

// ── Pie ────────────────────────────────────────────────────────────────────

function TextField({
	etiqueta: label,
	valor: value,
	defecto: fallback,
	onChange,
}: {
	etiqueta: string;
	valor: string | undefined;
	defecto?: string;
	onChange: (v: string | undefined) => void;
}) {
	// Se aplica al escribir (la carta se repinta en tiempo real); vacío es «el
	// de la colección», que se ve en gris.
	return (
		<Row apilarEnMovil etiqueta={label}>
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
	cambiar: change,
	colecciones: collections,
}: {
	design: CardDesign;
	cambiar: DesignUpdater;
	colecciones: Collection[];
}) {
	const { t } = useLang();
	const col = collections.find((c) => c.id === design.collection);
	const footer = design.footer;
	const put = (c: Partial<FooterOptions>) =>
		change((d) => ({ ...d, footer: { ...d.footer, ...c } }));
	return (
		<div className="flex flex-col gap-2.5">
			<Row
				apilarEnMovil
				etiqueta={t("Número de colección")}
				ayuda={t(
					"Se pone solo por el orden del deck («Renumerar»); si lo escribes, se queda el tuyo.",
				)}
			>
				<Input
					value={footer.number}
					onChange={(e) => put({ number: e.target.value, numberManual: true })}
					aria-label={t("Número de colección")}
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
					{t("Volver a numerar solo")}
				</Button>
			)}
			<TextField
				etiqueta={t("Rareza (letra)")}
				valor={footer.rarity}
				defecto={col?.rarityLetter ?? rarityLetterOf(design.card.rarity)}
				onChange={(rarity) => put({ rarity })}
			/>
			<TextField
				etiqueta={t("Código del set")}
				valor={footer.setCode}
				defecto={col?.setCode || design.card.set.toUpperCase()}
				onChange={(setCode) => put({ setCode })}
			/>
			<TextField
				etiqueta={t("Artista")}
				valor={footer.artist}
				defecto={col?.artist ?? design.card.artist ?? undefined}
				onChange={(artist) => put({ artist })}
			/>
			<TextField
				etiqueta={t("Créditos")}
				valor={footer.credit}
				defecto={col?.credit ?? undefined}
				onChange={(credit) => put({ credit })}
			/>
			<TextField
				etiqueta={t("Universo")}
				valor={footer.universe}
				defecto={col?.universe ?? undefined}
				onChange={(universe) => put({ universe })}
			/>
			<TextField
				etiqueta={t("Año")}
				valor={footer.year}
				defecto={col?.year ?? undefined}
				onChange={(year) => put({ year })}
			/>
			<Row apilarEnMovil etiqueta={t("Nombre original")}>
				<SelectField
					valor={design.options.originalName}
					opciones={ORIGINAL_NAMES.map((o) => ({ valor: o.valor, etiqueta: t(o.etiqueta) }))}
					onChange={(originalName) =>
						change((d) => ({ ...d, options: { ...d.options, originalName } }))
					}
					ancho="w-52"
				/>
			</Row>
			<p className="text-[11px] text-muted-foreground">
				{t("Lo que dejes vacío sale de la colección; la forma del pie se cambia en la colección.")}
			</p>
		</div>
	);
}
