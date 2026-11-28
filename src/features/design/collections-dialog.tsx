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

/** La plantilla del pie de fábrica (la misma que `PIE_DEFECTO` en Rust). */
const DEFAULT_FOOTER = "{num}\t{rarity}\t{original}\n{set} • {lang}\t{brush} {artist}";

/** Las letras de la casa (siempre están). */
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
 * **Colecciones**: lo que comparten las cartas de un mazo o una serie (marco,
 * emblema, pie, letras). Cambiar una colección cambia todas sus cartas.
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
	// En un teléfono no caben lado a lado: la lista y, al elegir una, su editor.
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

	// Los packs, también al descargar los marcos originales.
	const originalsVersion = useOriginalFrames((s) => s.version);
	const downloadablesVersion = useDownloadablePacks((s) => s.version);
	useEffect(() => {
		void originalsVersion;
		void downloadablesVersion;
		call("packs_list", {})
			.then(setPacks)
			.catch(() => {});
	}, [originalsVersion, downloadablesVersion]);

	// Al cerrar, si se guardó algo, se rehacen las miniaturas viejas.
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
		setDraft(newCollection(t("Nueva colección")));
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
			useUi.getState().anunciar(t("Colección guardada"));
		} catch (e) {
			toast.error(message(e));
		} finally {
			setSaving(false);
		}
	};

	/** Una copia guardada (con su emblema); se abre si no hay cambios a medias. */
	const duplicate = async (c: Collection) => {
		try {
			const copy = await call("collection_save", {
				collection: { ...c, id: "", name: t("{n} (copia)", { n: c.name }) },
			});
			await reload();
			if (!changed) {
				setChosen(copy.id);
				setDraft(copy);
			}
			useUi.getState().anunciar(t("Colección duplicada"));
		} catch (e) {
			toast.error(message(e));
		}
	};

	const remove = async (c: Collection) => {
		try {
			await call("collection_delete", { id: c.id });
			const cs = await reload();
			// Si era la abierta, se abre la primera; si no, sigue la que estaba.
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
			{/* En el editor del teléfono, la barra de volver hace de título: el alto es para los campos. */}
			<DialogHeader className={cn(mobile && inEditor && "sr-only")}>
				<DialogTitle>{t("Colecciones")}</DialogTitle>
				<DialogDescription className="text-xs">
					{t(
						"Lo que comparten las cartas de un mazo o una serie: marco, emblema, pie y letras. Cambiar una colección cambia todas sus cartas.",
					)}
				</DialogDescription>
			</DialogHeader>
			{mobile && inEditor && (
				<div className="-mt-2 pr-8 landscape:[[data-teclado]_&]:hidden">
					<SectionBar titulo={t("Colecciones")} onVolver={() => setInEditor(false)} />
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
						{t("Nueva colección")}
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
								<li className="text-xs text-muted-foreground">
									{t("Todavía no hay colecciones.")}
								</li>
							)}
							{chosen === "" && (
								<li className="rounded-md bg-muted px-2 py-1.5 text-xs font-medium italic ring-1 ring-primary/50">
									{draft?.name || t("Nueva colección")}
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
											{t("Borrar")}
										</Button>
										<Button size="sm" variant="ghost" onClick={() => void duplicate(original)}>
											<Icon icon="lucide:copy" />
											{t("Duplicar")}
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
										{t("Descartar")}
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
										{t("Guardar")}
									</Button>
								</div>
							</div>
						</>
					) : (
						<div className="flex flex-1 items-center justify-center p-6 text-center text-xs text-muted-foreground">
							{t("Crea una colección para compartir marco, emblema y pie entre cartas.")}
						</div>
					)}
				</div>
			</div>
			<ConfirmDialog
				abierto={!!deletion}
				onCerrar={() => setDeletion(null)}
				titulo={t("¿Borrar la colección «{nombre}»?", { nombre: deletion?.name ?? "" })}
				descripcion={t(
					"Sus cartas se quedan con su diseño, pero vuelven al marco y al pie de fábrica.",
				)}
				accion={t("Borrar")}
				destructiva
				onConfirmar={() => deletion && remove(deletion)}
			/>
		</AdaptiveDialog>
	);
}

/** Una colección de la lista, con su menú (duplicar y borrar) al pasar por encima. */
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
						aria-label={t("Más acciones")}
					>
						<Icon icon="lucide:more-horizontal" />
					</Button>
				</DropdownMenuTrigger>
				<DropdownMenuContent align="start" className="text-xs">
					<DropdownMenuItem onSelect={onDuplicate}>
						<Icon icon="lucide:copy" />
						{t("Duplicar")}
					</DropdownMenuItem>
					<DropdownMenuSeparator />
					<DropdownMenuItem variant="destructive" onSelect={onDelete}>
						<Icon icon="lucide:trash-2" />
						{t("Borrar")}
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

/** Un texto opcional: vacío es «sin valor». */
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
	// La plantilla del pie de otro idioma de diseño, solo si el deck lo usa
	// (sin ella, sale la inglesa).
	const designLang = settings?.designLang ?? "es";
	const put = (p: Partial<Collection>) => onChange({ ...c, ...p });
	const fontOptions = useMemo(
		() => [
			{ valor: "__pack", etiqueta: t("La del pack") },
			...families.map((f) => ({ valor: f, etiqueta: f })),
		],
		[families, t],
	);

	const uploadEmblem = async () => {
		try {
			const r = await openForImport({
				multiple: false,
				filters: [{ name: t("Imágenes"), extensions: ["png", "webp", "jpg", "jpeg"] }],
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
			<Row apilarEnMovil etiqueta={t("Nombre")}>
				<Input
					value={c.name}
					onChange={(e) => put({ name: e.target.value })}
					aria-label={t("Nombre")}
					className="h-7 w-52 text-xs"
				/>
			</Row>
			<Row apilarEnMovil etiqueta={t("Estilo de las cartas nuevas")}>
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

			<Heading>{t("Marco")}</Heading>
			<FrameEditor marco={c.frame} onChange={(frame) => put({ frame })} packs={packs} />

			<Heading>{t("Emblema")}</Heading>
			<Row
				apilarEnMovil
				etiqueta={t("Emblema de la colección")}
				ayuda={t("El adorno a la derecha de la línea de tipo, igual en todas sus cartas.")}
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
					{c.emblem ? t("Cambiar…") : t("Subir…")}
				</Button>
				{c.emblem && (
					<Button
						size="sm"
						variant="ghost"
						onClick={() => put({ emblem: undefined })}
						aria-label={t("Quitar emblema")}
					>
						<Icon icon="lucide:x" />
					</Button>
				)}
			</Row>

			<Heading>{t("Letras")}</Heading>
			<Row apilarEnMovil etiqueta={t("Letra del título")}>
				<SelectField
					valor={c.fontTitle ?? "__pack"}
					opciones={fontOptions}
					onChange={(v) => put({ fontTitle: v === "__pack" ? undefined : v })}
					ancho="w-52"
				/>
			</Row>
			<Row apilarEnMovil etiqueta={t("Letra de las reglas")}>
				<SelectField
					valor={c.fontRules ?? "__pack"}
					opciones={fontOptions}
					onChange={(v) => put({ fontRules: v === "__pack" ? undefined : v })}
					ancho="w-52"
				/>
			</Row>
			<Row
				apilarEnMovil
				etiqueta={t("Grosor del título")}
				ayuda={t(
					"Una letra que ya es gruesa puede ir sin negrita. Si la letra no tiene ese grosor, sale el más parecido.",
				)}
			>
				<WeightPicker valor={c.weightTitle} onChange={(weightTitle) => put({ weightTitle })} />
			</Row>
			<Row apilarEnMovil etiqueta={t("Grosor de la línea de tipo")}>
				<WeightPicker valor={c.weightType} onChange={(weightType) => put({ weightType })} />
			</Row>
			<Row apilarEnMovil etiqueta={t("Grosor de las reglas")}>
				<WeightPicker valor={c.weightRules} onChange={(weightRules) => put({ weightRules })} />
			</Row>
			<SliderRow
				etiqueta={t("Estrechar los títulos largos hasta")}
				valor={Math.round(c.titleSqueezeMin * 100)}
				min={55}
				max={75}
				sufijo="%"
				onChange={(v) =>
					put({
						titleSqueezeMin: v / 100,
						// El mínimo no puede ser más estrecho que el límite.
						titleSqueezeBase: Math.max(c.titleSqueezeBase, v / 100),
					})
				}
			/>
			<SliderRow
				etiqueta={t("Estrechar siempre al menos")}
				valor={Math.round(c.titleSqueezeBase * 100)}
				min={Math.round(c.titleSqueezeMin * 100)}
				max={100}
				sufijo="%"
				onChange={(v) => put({ titleSqueezeBase: v / 100 })}
			/>
			<p className="-mt-1 text-[11px] text-muted-foreground">
				{t(
					"El título y la línea de tipo van siempre así de estrechos, quepan o no; si aun así no caben, se estrechan más hasta el límite de arriba. Al 100 %, sin estrechar.",
				)}
			</p>

			<Heading>{t("Pie")}</Heading>
			<Row apilarEnMovil etiqueta={t("Nombre original")}>
				<SelectField
					valor={c.originalName}
					opciones={ORIGINAL_NAMES.map((o) => ({
						valor: o.valor,
						etiqueta: o.valor === "auto" ? t("Automático (en el pie)") : t(o.etiqueta),
					}))}
					onChange={(originalName) => put({ originalName })}
					ancho="w-52"
				/>
			</Row>
			<OptionalField
				etiqueta={t("Código del set")}
				valor={c.setCode || undefined}
				placeholder={t("El de la carta")}
				onChange={(v) => put({ setCode: (v ?? "").toUpperCase() })}
			/>
			<OptionalField
				etiqueta={t("Rareza (letra)")}
				valor={c.rarityLetter}
				placeholder={t("La de la carta")}
				onChange={(rarityLetter) => put({ rarityLetter })}
			/>
			<OptionalField
				etiqueta={t("Artista")}
				valor={c.artist}
				placeholder={t("El de la carta")}
				onChange={(artist) => put({ artist })}
			/>
			<OptionalField
				etiqueta={t("Créditos")}
				valor={c.credit}
				onChange={(credit) => put({ credit })}
			/>
			<OptionalField
				etiqueta={t("Universo")}
				valor={c.universe}
				onChange={(universe) => put({ universe })}
			/>
			<OptionalField etiqueta={t("Año")} valor={c.year} onChange={(year) => put({ year })} />
			<FooterTemplateField
				etiqueta={t("Plantilla del pie en español")}
				valor={c.footerTemplate.es}
				onChange={(es) => put({ footerTemplate: { ...c.footerTemplate, es } })}
			/>
			<FooterTemplateField
				etiqueta={t("Plantilla del pie en inglés")}
				valor={c.footerTemplate.en}
				onChange={(en) => put({ footerTemplate: { ...c.footerTemplate, en } })}
			/>
			{designLang !== "es" && designLang !== "en" && (
				<FooterTemplateField
					etiqueta={t("Plantilla del pie ({idioma})", { idioma: languageInfo(designLang).nativo })}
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
					"Fichas: {num} {rarity} {original} {set} {lang} {artist} {credit} {universe} {year} {brush} {star}. Un tabulador separa columnas; una línea nueva, filas; lo que va tras {>}, a la derecha. Vacía, la de fábrica. Si no pone {universe}, {year} ni {credit}, salen solos a la derecha de la última línea.",
				)}
			</p>

			<Heading>{t("Ajustes finos")}</Heading>
			<FineTuningFields
				valor={c.fineTuning ?? NO_FINE_TUNING}
				onChange={(f) => put({ fineTuning: hasFineTuning(f) ? f : undefined })}
			/>
		</div>
	);
}

/** La plantilla se escribe con «\t» visible para poder teclear columnas. */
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

/** Los grosores que se pueden pedir (la letra da el más parecido que tenga). */
const WEIGHTS = [
	{ valor: 400, etiqueta: markForTranslation("Normal") },
	{ valor: 500, etiqueta: markForTranslation("Media") },
	{ valor: 600, etiqueta: markForTranslation("Seminegrita") },
	{ valor: 700, etiqueta: markForTranslation("Negrita") },
	{ valor: 800, etiqueta: markForTranslation("Extranegrita") },
	{ valor: 900, etiqueta: markForTranslation("Negra") },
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
				{ valor: "__pack", etiqueta: t("El del pack") },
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
