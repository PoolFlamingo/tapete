import { useCallback, useEffect, useMemo, useState } from "react";
import { toast } from "sonner";
import type { Collection } from "@/bindings/Collection";
import type { FontInfo } from "@/bindings/FontInfo";
import type { PackInfo } from "@/bindings/PackInfo";
import { AdaptiveDialog } from "@/components/adaptive-dialog";
import { ConfirmDialog } from "@/components/confirm";
import { Row, SelectField, SliderRow } from "@/components/fields";
import { Icon } from "@/components/icon";
import { markForTranslation, useLang } from "@/components/language-provider";
import { SectionBar } from "@/components/section-list";
import { Button } from "@/components/ui/button";
import { Dialog, DialogDescription, DialogHeader, DialogTitle } from "@/components/ui/dialog";
import {
	DropdownMenu,
	DropdownMenuContent,
	DropdownMenuItem,
	DropdownMenuSeparator,
	DropdownMenuTrigger,
} from "@/components/ui/dropdown-menu";
import { Input } from "@/components/ui/input";
import { ScrollArea } from "@/components/ui/scroll-area";
import { byLanguage, hasLanguage, withLanguage } from "@/lib/by-language";
import { openForImport } from "@/lib/dialogs";
import { useFormFactor } from "@/lib/form-factor";
import { encodeParams, NEUTRAL_EDITS, thumbnailUrl } from "@/lib/image-url";
import { call } from "@/lib/ipc";
import { languageInfo } from "@/lib/languages";
import { backOnEscape } from "@/lib/mobile-section";
import { useCloseGuardState } from "@/lib/open-dialogs";
import { cn } from "@/lib/utils";
import { useDeck } from "@/stores/deck-store";
import { useUi } from "@/stores/ui-store";
import { useDownloadablePacks } from "./downloadable-packs";
import { FineTuningFields, hasFineTuning, NO_FINE_TUNING } from "./fine-tuning";
import { FrameEditor } from "./form";
import { useOriginalFrames } from "./original-frames";
import { rebuildThumbnails } from "./renumber";
import { chooseStyle, ownStylesOf, styleOptions, styleValue } from "./styles";
import { ORIGINAL_NAMES } from "./texts";

/** The factory footer template (the same as `DEFAULT_FOOTER` in Rust). */
const DEFAULT_FOOTER = "{num}\t{rarity}\t{original}\n{set} • {lang}\t{brush} {artist}";

/** The house fonts (always there). */
const HOUSE_FONTS = ["Spectral", "Montserrat"];

function newCollection(name: string): Collection {
	return {
		id: "",
		name: name,
		defaultStyle: "borderless",
		frame: { pack: "builtin", color: { kind: "auto" }, crown: "auto", rulesBox: { kind: "auto" } },
		setCode: "",
		originalName: "auto",
		footerTemplate: { es: "", en: "" },
		titleSqueezeMin: 0.65,
		titleSqueezeBase: 1,
	};
}

/**
 * **Collections**: what the cards of a deck or a series share (frame, emblem, footer, fonts).
 * Changing a collection changes all its cards.
 */
export function CollectionsDialog() {
	const isOpen = useUi((s) => s.dialogo?.tipo === "colecciones");
	return (
		<Dialog open={isOpen} onOpenChange={(o) => !o && useUi.getState().abrir(null)}>
			{isOpen && <Content />}
		</Dialog>
	);
}

function Content() {
	const { t, mensaje: message } = useLang();
	// On a phone they do not fit side by side: the list and, on picking one, its editor.
	const mobile = useFormFactor().tamano === "movil";
	const [inEditor, setInEditor] = useState(false);
	const [list, setList] = useState<Collection[] | null>(null);
	const [packs, setPacks] = useState<PackInfo[]>([]);
	const [fonts, setFonts] = useState<FontInfo[]>([]);
	const [chosen, setChosen] = useState<string | null>(null);
	const [draft, setDraft] = useState<Collection | null>(null);
	const [saving, setSaving] = useState(false);
	const [deletion, setDeletion] = useState<Collection | null>(null);
	const [touched, setTouched] = useState(false);

	const reload = useCallback(async () => {
		try {
			const cs = await call("collection_list", {});
			setList(cs);
			return cs;
		} catch (e) {
			toast.error(message(e));
			setList([]);
			return [];
		}
	}, [message]);

	useEffect(() => {
		void reload().then((cs) => {
			const first = cs[0];
			if (first) {
				setChosen(first.id);
				setDraft(first);
			}
		});
		call("fonts_list", {})
			.then(setFonts)
			.catch(() => {});
	}, [reload]);

	// The packs, also after downloading the original frames.
	const originalsVersion = useOriginalFrames((s) => s.version);
	const downloadablesVersion = useDownloadablePacks((s) => s.version);
	useEffect(() => {
		void originalsVersion;
		void downloadablesVersion;
		call("packs_list", {})
			.then(setPacks)
			.catch(() => {});
	}, [originalsVersion, downloadablesVersion]);

	// On close, if anything was saved, the old thumbnails are redone.
	useEffect(() => {
		return () => {
			if (touched) void rebuildThumbnails();
		};
	}, [touched]);

	const original = list?.find((c) => c.id === chosen) ?? null;
	const changed = !!draft && JSON.stringify(draft) !== JSON.stringify(original ?? null);

	const choose = (c: Collection) => {
		setChosen(c.id);
		setDraft(c);
		setInEditor(true);
	};
	const create = () => {
		setChosen("");
		setDraft(newCollection(t("New collection")));
		setInEditor(true);
	};

	const save = async () => {
		if (!draft?.name.trim()) return;
		setSaving(true);
		try {
			const saved = await call("collection_save", {
				collection: { ...draft, name: draft.name.trim() },
			});
			await reload();
			setChosen(saved.id);
			setDraft(saved);
			setTouched(true);
			useUi.getState().anunciar(t("Collection saved"));
		} catch (e) {
			toast.error(message(e));
		} finally {
			setSaving(false);
		}
	};

	/** A saved copy (with its emblem); it opens if there are no half-made changes. */
	const duplicate = async (c: Collection) => {
		try {
			const copy = await call("collection_save", {
				collection: { ...c, id: "", name: t("{n} (copy)", { n: c.name }) },
			});
			await reload();
			if (!changed) {
				setChosen(copy.id);
				setDraft(copy);
			}
			useUi.getState().anunciar(t("Collection duplicated"));
		} catch (e) {
			toast.error(message(e));
		}
	};

	const remove = async (c: Collection) => {
		try {
			await call("collection_delete", { id: c.id });
			const cs = await reload();
			// If it was the open one, the first one opens; otherwise the one that was open stays.
			if (c.id === chosen) {
				const first = cs[0] ?? null;
				setChosen(first?.id ?? null);
				setDraft(first);
				setInEditor(false);
			}
			setTouched(true);
		} catch (e) {
			toast.error(message(e));
		}
	};

	useCloseGuardState({ enCurso: false, sinGuardar: changed });
	return (
		<AdaptiveDialog
			className="flex h-[min(86vh,760px)] flex-col sm:max-w-4xl"
			cambiosSinGuardar={changed}
			onEscapeKeyDown={backOnEscape(mobile && inEditor, () => setInEditor(false))}
		>
			{/* In the phone editor, the back bar acts as the title: the height is for the fields. */}
			<DialogHeader className={cn(mobile && inEditor && "sr-only")}>
				<DialogTitle>{t("Collections")}</DialogTitle>
				<DialogDescription className="text-xs">
					{t(
						"What the cards of a deck or a series share: frame, emblem, footer and fonts. Changing a collection changes all its cards.",
					)}
				</DialogDescription>
			</DialogHeader>
			{mobile && inEditor && (
				<div className="-mt-2 pr-8 landscape:[[data-teclado]_&]:hidden">
					<SectionBar titulo={t("Collections")} onVolver={() => setInEditor(false)} />
				</div>
			)}
			<div className="flex min-h-0 flex-1 gap-2.5">
				<div
					className={cn(
						"flex flex-col gap-2.5 rounded-md border p-2.5",
						mobile ? "min-w-0 flex-1" : "w-56 shrink-0",
						mobile && inEditor && "hidden",
					)}
				>
					<Button size="sm" variant="outline" onClick={create}>
						<Icon icon="lucide:plus" />
						{t("New collection")}
					</Button>
					<ScrollArea className="min-h-0 flex-1">
						<ul className="flex flex-col gap-1 p-1 pr-2.5">
							{list === null && (
								<Icon
									icon="lucide:loader-2"
									className="mx-auto size-4 animate-spin text-muted-foreground"
								/>
							)}
							{list?.length === 0 && chosen !== "" && (
								<li className="text-xs text-muted-foreground">{t("No collections yet.")}</li>
							)}
							{chosen === "" && (
								<li className="rounded-md bg-muted px-2 py-1.5 text-xs font-medium italic ring-1 ring-primary/50">
									{draft?.name || t("New collection")}
								</li>
							)}
							{list?.map((c) => (
								<CollectionRow
									key={c.id}
									c={c}
									elegida={chosen === c.id}
									onElegir={() => choose(c)}
									onDuplicar={() => void duplicate(c)}
									onBorrar={() => setDeletion(c)}
								/>
							))}
						</ul>
					</ScrollArea>
				</div>
				<div
					className={cn(
						"flex min-w-0 flex-1 flex-col rounded-md border",
						mobile && !inEditor && "hidden",
					)}
				>
					{draft ? (
						<>
							<ScrollArea className="min-h-0 flex-1">
								<Editor c={draft} onChange={setDraft} packs={packs} familias={familiesOf(fonts)} />
							</ScrollArea>
							<div className="flex shrink-0 flex-wrap items-center gap-1.5 border-t p-2.5 landscape:[[data-formato=movil][data-teclado]_&]:hidden">
								{original && (
									<>
										<Button size="sm" variant="ghost" onClick={() => setDeletion(original)}>
											<Icon icon="lucide:trash-2" />
											{t("Delete")}
										</Button>
										<Button size="sm" variant="ghost" onClick={() => void duplicate(original)}>
											<Icon icon="lucide:copy" />
											{t("Duplicate")}
										</Button>
									</>
								)}
								<div className="ml-auto flex gap-1.5">
									<Button
										size="sm"
										variant="ghost"
										disabled={!changed}
										onClick={() => (original ? setDraft(original) : create())}
									>
										{t("Discard")}
									</Button>
									<Button
										size="sm"
										onClick={save}
										disabled={!changed || saving || !draft.name.trim()}
									>
										{saving ? (
											<Icon icon="lucide:loader-2" className="animate-spin" />
										) : (
											<Icon icon="lucide:save" />
										)}
										{t("Save")}
									</Button>
								</div>
							</div>
						</>
					) : (
						<div className="flex flex-1 items-center justify-center p-6 text-center text-xs text-muted-foreground">
							{t("Create a collection to share frame, emblem and footer between cards.")}
						</div>
					)}
				</div>
			</div>
			<ConfirmDialog
				abierto={!!deletion}
				onCerrar={() => setDeletion(null)}
				titulo={t("Delete the collection “{nombre}”?", { nombre: deletion?.name ?? "" })}
				descripcion={t("Its cards keep their design, but go back to the default frame and footer.")}
				accion={t("Delete")}
				destructiva
				onConfirmar={() => deletion && remove(deletion)}
			/>
		</AdaptiveDialog>
	);
}

/** A collection in the list, with its menu (duplicate and delete) on hover. */
function CollectionRow({
	c,
	elegida: chosen,
	onElegir: onPick,
	onDuplicar: onDuplicate,
	onBorrar: onDelete,
}: {
	c: Collection;
	elegida: boolean;
	onElegir: () => void;
	onDuplicar: () => void;
	onBorrar: () => void;
}) {
	const { t } = useLang();
	return (
		<li
			className={cn(
				"group flex items-center rounded-md text-xs hover:bg-muted",
				chosen && "bg-muted font-medium ring-1 ring-primary/50",
			)}
		>
			<button
				type="button"
				onClick={onPick}
				className="min-w-0 flex-1 truncate px-2 py-1.5 text-left [[data-tactil]_&]:py-3"
			>
				{c.name}
			</button>
			<DropdownMenu>
				<DropdownMenuTrigger asChild>
					<Button
						size="icon-xs"
						variant="ghost"
						className="mr-0.5 hidden group-hover:inline-flex data-[state=open]:inline-flex"
						aria-label={t("More actions")}
					>
						<Icon icon="lucide:more-horizontal" />
					</Button>
				</DropdownMenuTrigger>
				<DropdownMenuContent align="start" className="text-xs">
					<DropdownMenuItem onSelect={onDuplicate}>
						<Icon icon="lucide:copy" />
						{t("Duplicate")}
					</DropdownMenuItem>
					<DropdownMenuSeparator />
					<DropdownMenuItem variant="destructive" onSelect={onDelete}>
						<Icon icon="lucide:trash-2" />
						{t("Delete")}
					</DropdownMenuItem>
				</DropdownMenuContent>
			</DropdownMenu>
		</li>
	);
}

function familiesOf(fonts: FontInfo[]): string[] {
	const all = new Set(HOUSE_FONTS);
	for (const l of fonts) for (const f of l.familias) all.add(f);
	return [...all].sort((a, b) => a.localeCompare(b));
}

/** An optional text: empty means “no value”. */
function OptionalField({
	etiqueta: label,
	valor: value,
	onChange,
	placeholder,
	ancho: width = "w-52",
}: {
	etiqueta: string;
	valor: string | undefined;
	onChange: (v: string | undefined) => void;
	placeholder?: string;
	ancho?: string;
}) {
	return (
		<Row apilarEnMovil etiqueta={label}>
			<Input
				value={value ?? ""}
				placeholder={placeholder}
				onChange={(e) => onChange(e.target.value === "" ? undefined : e.target.value)}
				aria-label={label}
				className={cn("h-7 text-xs", width)}
			/>
		</Row>
	);
}

function Heading({ children }: { children: React.ReactNode }) {
	return (
		<h3 className="pt-1 text-[11px] font-semibold tracking-wide text-muted-foreground uppercase">
			{children}
		</h3>
	);
}

function Editor({
	c,
	onChange,
	packs,
	familias: families,
}: {
	c: Collection;
	onChange: (c: Collection) => void;
	packs: PackInfo[];
	familias: string[];
}) {
	const { t, mensaje: message, lang } = useLang();
	const settings = useDeck((s) => s.deck?.settings);
	// The footer template of another design language, only if the deck uses it (without it, the
	// English one comes out).
	const designLang = settings?.designLang ?? "es";
	const put = (p: Partial<Collection>) => onChange({ ...c, ...p });
	const fontOptions = useMemo(
		() => [
			{ valor: "__pack", etiqueta: t("The pack's##feminine") },
			...families.map((f) => ({ valor: f, etiqueta: f })),
		],
		[families, t],
	);

	const uploadEmblem = async () => {
		try {
			const r = await openForImport({
				multiple: false,
				filters: [{ name: t("Images"), extensions: ["png", "webp", "jpg", "jpeg"] }],
			});
			if (!r?.[0]) return;
			const [img] = await call("blob_import_files", { paths: [r[0]] });
			if (img) put({ emblem: img });
		} catch (e) {
			toast.error(message(e));
		}
	};

	return (
		<div className="flex flex-col gap-2.5 p-3 pr-4">
			<Heading>{t("General")}</Heading>
			<Row apilarEnMovil etiqueta={t("Name")}>
				<Input
					value={c.name}
					onChange={(e) => put({ name: e.target.value })}
					aria-label={t("Name")}
					className="h-7 w-52 text-xs"
				/>
			</Row>
			<Row apilarEnMovil etiqueta={t("Style for new cards")}>
				<SelectField
					valor={styleValue(
						c.defaultStyle,
						c.estiloPackDefecto,
						packs.find((p) => p.id === c.frame.pack),
					)}
					opciones={styleOptions(
						t,
						lang,
						ownStylesOf(packs, c.frame.pack),
						styleValue(
							c.defaultStyle,
							c.estiloPackDefecto,
							packs.find((p) => p.id === c.frame.pack),
						),
					)}
					onChange={(v) => {
						const e = chooseStyle(v, ownStylesOf(packs, c.frame.pack), c.defaultStyle);
						put({ defaultStyle: e.style, estiloPackDefecto: e.estiloPack });
					}}
					ancho="w-52"
				/>
			</Row>

			<Heading>{t("Frame")}</Heading>
			<FrameEditor marco={c.frame} onChange={(frame) => put({ frame })} packs={packs} />

			<Heading>{t("Emblem")}</Heading>
			<Row
				apilarEnMovil
				etiqueta={t("Collection emblem")}
				ayuda={t("The ornament to the right of the type line, the same on all its cards.")}
			>
				{c.emblem && settings && (
					<img
						src={thumbnailUrl(c.emblem.blob, encodeParams(settings, NEUTRAL_EDITS, false, 0), 146)}
						alt=""
						className="size-7 rounded border bg-muted object-contain"
					/>
				)}
				<Button size="sm" variant="outline" onClick={uploadEmblem}>
					<Icon icon="lucide:upload" />
					{c.emblem ? t("Change…") : t("Upload…")}
				</Button>
				{c.emblem && (
					<Button
						size="sm"
						variant="ghost"
						onClick={() => put({ emblem: undefined })}
						aria-label={t("Remove emblem")}
					>
						<Icon icon="lucide:x" />
					</Button>
				)}
			</Row>

			<Heading>{t("Fonts")}</Heading>
			<Row apilarEnMovil etiqueta={t("Title font")}>
				<SelectField
					valor={c.fontTitle ?? "__pack"}
					opciones={fontOptions}
					onChange={(v) => put({ fontTitle: v === "__pack" ? undefined : v })}
					ancho="w-52"
				/>
			</Row>
			<Row apilarEnMovil etiqueta={t("Rules font")}>
				<SelectField
					valor={c.fontRules ?? "__pack"}
					opciones={fontOptions}
					onChange={(v) => put({ fontRules: v === "__pack" ? undefined : v })}
					ancho="w-52"
				/>
			</Row>
			<Row
				apilarEnMovil
				etiqueta={t("Title weight")}
				ayuda={t(
					"A font that's already heavy can go without bold. If the font doesn't have that weight, the closest one is used.",
				)}
			>
				<WeightPicker valor={c.weightTitle} onChange={(weightTitle) => put({ weightTitle })} />
			</Row>
			<Row apilarEnMovil etiqueta={t("Type line weight")}>
				<WeightPicker valor={c.weightType} onChange={(weightType) => put({ weightType })} />
			</Row>
			<Row apilarEnMovil etiqueta={t("Rules text weight")}>
				<WeightPicker valor={c.weightRules} onChange={(weightRules) => put({ weightRules })} />
			</Row>
			<SliderRow
				etiqueta={t("Squeeze long titles down to")}
				valor={Math.round(c.titleSqueezeMin * 100)}
				min={55}
				max={75}
				sufijo="%"
				onChange={(v) =>
					put({
						titleSqueezeMin: v / 100,
						// The minimum cannot be narrower than the limit.
						titleSqueezeBase: Math.max(c.titleSqueezeBase, v / 100),
					})
				}
			/>
			<SliderRow
				etiqueta={t("Always condense at least")}
				valor={Math.round(c.titleSqueezeBase * 100)}
				min={Math.round(c.titleSqueezeMin * 100)}
				max={100}
				sufijo="%"
				onChange={(v) => put({ titleSqueezeBase: v / 100 })}
			/>
			<p className="-mt-1 text-[11px] text-muted-foreground">
				{t(
					"The title and type line are always this condensed, whether they fit or not; if they still don't fit, they're condensed further down to the limit above. At 100%, no condensing.",
				)}
			</p>

			<Heading>{t("Footer")}</Heading>
			<Row apilarEnMovil etiqueta={t("Original name")}>
				<SelectField
					valor={c.originalName}
					opciones={ORIGINAL_NAMES.map((o) => ({
						valor: o.valor,
						etiqueta: o.valor === "auto" ? t("Automatic (in the footer)") : t(o.etiqueta),
					}))}
					onChange={(originalName) => put({ originalName })}
					ancho="w-52"
				/>
			</Row>
			<OptionalField
				etiqueta={t("Set code")}
				valor={c.setCode || undefined}
				placeholder={t("The card's")}
				onChange={(v) => put({ setCode: (v ?? "").toUpperCase() })}
			/>
			<OptionalField
				etiqueta={t("Rarity (letter)")}
				valor={c.rarityLetter}
				placeholder={t("The card's##feminine")}
				onChange={(rarityLetter) => put({ rarityLetter })}
			/>
			<OptionalField
				etiqueta={t("Artist")}
				valor={c.artist}
				placeholder={t("The card's")}
				onChange={(artist) => put({ artist })}
			/>
			<OptionalField
				etiqueta={t("Credits")}
				valor={c.credit}
				onChange={(credit) => put({ credit })}
			/>
			<OptionalField
				etiqueta={t("Universe")}
				valor={c.universe}
				onChange={(universe) => put({ universe })}
			/>
			<OptionalField etiqueta={t("Year")} valor={c.year} onChange={(year) => put({ year })} />
			<FooterTemplateField
				etiqueta={t("Spanish footer template")}
				valor={c.footerTemplate.es}
				onChange={(es) => put({ footerTemplate: { ...c.footerTemplate, es } })}
			/>
			<FooterTemplateField
				etiqueta={t("English footer template")}
				valor={c.footerTemplate.en}
				onChange={(en) => put({ footerTemplate: { ...c.footerTemplate, en } })}
			/>
			{designLang !== "es" && designLang !== "en" && (
				<FooterTemplateField
					etiqueta={t("Footer template ({idioma})", { idioma: languageInfo(designLang).nativo })}
					valor={
						hasLanguage(c.footerTemplate, designLang)
							? byLanguage(c.footerTemplate, designLang)
							: ""
					}
					onChange={(v) => put({ footerTemplate: withLanguage(c.footerTemplate, designLang, v) })}
				/>
			)}
			<p className="text-[11px] leading-relaxed text-muted-foreground">
				{t(
					"Tokens: {num} {rarity} {original} {set} {lang} {artist} {credit} {universe} {year} {brush} {star}. A tab separates columns; a new line, rows; whatever follows {>} goes on the right. Empty means the default one. If it doesn't use {universe}, {year} or {credit}, they go on the right of the last line on their own.",
				)}
			</p>

			<Heading>{t("Fine tuning")}</Heading>
			<FineTuningFields
				valor={c.fineTuning ?? NO_FINE_TUNING}
				onChange={(f) => put({ fineTuning: hasFineTuning(f) ? f : undefined })}
			/>
		</div>
	);
}

/** The template is written with a visible “\t” so that columns can be typed. */
function FooterTemplateField({
	etiqueta: label,
	valor: value,
	onChange,
}: {
	etiqueta: string;
	valor: string;
	onChange: (v: string) => void;
}) {
	const visible = (s: string) => s.replaceAll("\t", "\\t");
	return (
		<div className="flex flex-col gap-1.5">
			<span className="text-xs text-foreground/90">{label}</span>
			<textarea
				value={visible(value)}
				placeholder={visible(DEFAULT_FOOTER)}
				onChange={(e) => onChange(e.target.value.replaceAll("\\t", "\t"))}
				aria-label={label}
				rows={2}
				className="w-full resize-none rounded-md border border-input bg-transparent px-2.5 py-1.5 font-mono text-[11px] shadow-xs outline-none placeholder:text-muted-foreground focus-visible:border-ring focus-visible:ring-[3px] focus-visible:ring-ring/50"
			/>
		</div>
	);
}

/** The weights that can be requested (the font gives the closest one it has). */
const WEIGHTS = [
	{ valor: 400, etiqueta: markForTranslation("Normal") },
	{ valor: 500, etiqueta: markForTranslation("Medium##average") },
	{ valor: 600, etiqueta: markForTranslation("Semibold") },
	{ valor: 700, etiqueta: markForTranslation("Bold") },
	{ valor: 800, etiqueta: markForTranslation("Extra bold") },
	{ valor: 900, etiqueta: markForTranslation("Black##feminine") },
];

function WeightPicker({
	valor: value,
	onChange,
}: {
	valor: number | undefined;
	onChange: (v: number | undefined) => void;
}) {
	const { t } = useLang();
	return (
		<SelectField
			valor={value === undefined ? "__pack" : String(value)}
			opciones={[
				{ valor: "__pack", etiqueta: t("The pack's") },
				...WEIGHTS.map((g) => ({
					valor: String(g.valor),
					etiqueta: `${t(g.etiqueta)} (${g.valor})`,
				})),
			]}
			onChange={(v) => onChange(v === "__pack" ? undefined : Number(v))}
			ancho="w-52"
		/>
	);
}
