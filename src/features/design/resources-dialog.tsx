import { useCallback, useEffect, useRef, useState } from "react";
import { toast } from "sonner";
import type { DownloadablePackInfo } from "@/bindings/DownloadablePackInfo";
import type { ExtraKind } from "@/bindings/ExtraKind";
import type { FontInfo } from "@/bindings/FontInfo";
import type { FreeFont } from "@/bindings/FreeFont";
import type { PackInfo } from "@/bindings/PackInfo";
import type { SymbolsInfo } from "@/bindings/SymbolsInfo";
import { AdaptiveDialog } from "@/components/adaptive-dialog";
import { Icon } from "@/components/icon";
import { markForTranslation, useLang } from "@/components/language-provider";
import { TouchHelp } from "@/components/touch-help";
import { Button } from "@/components/ui/button";
import { Dialog, DialogDescription, DialogHeader, DialogTitle } from "@/components/ui/dialog";
import { Progress } from "@/components/ui/progress";
import { ScrollArea } from "@/components/ui/scroll-area";
import { Tabs, TabsContent, TabsList, TabsTrigger } from "@/components/ui/tabs";
import { WithTooltip } from "@/components/ui/with-tooltip";
import { customCard } from "@/lib/cards";
import { insertCards } from "@/lib/deck-ops";
import { openForImport } from "@/lib/dialogs";
import { extraUrl } from "@/lib/image-url";
import { call } from "@/lib/ipc";
import { localeOf } from "@/lib/languages";
import { isMobile, useIsMobile } from "@/lib/platform";
import { cn } from "@/lib/utils";
import { useDeck } from "@/stores/deck-store";
import { useUi } from "@/stores/ui-store";
import { useDownloadablePacks } from "./downloadable-packs";
import { ORIGINAL_ID, useOriginalFrames } from "./original-frames";
import { rebuildThumbnails } from "./renumber";
import { STYLES } from "./texts";

/**
 * **Letras, marcos y símbolos**: las letras y los packs de marcos importados
 * (las de la casa siempre están) y el estado de los símbolos de maná.
 */
export function ResourcesDialog() {
	const isOpen = useUi((s) => s.dialogo?.tipo === "recursosDiseno");
	return (
		<Dialog open={isOpen} onOpenChange={(o) => !o && useUi.getState().abrir(null)}>
			{isOpen && <Content />}
		</Dialog>
	);
}

function kb(bytes: bigint | number): string {
	return `${Math.max(1, Math.round(Number(bytes) / 1024))} KB`;
}

function Content() {
	const mobile = useIsMobile();
	const { t, lang, mensaje: message } = useLang();
	const [fonts, setFonts] = useState<FontInfo[] | null>(null);
	const [packs, setPacks] = useState<PackInfo[] | null>(null);
	const [symbols, setSymbols] = useState<SymbolsInfo | null>(null);
	const [busy, setBusy] = useState<string | null>(null);
	const touched = useRef(false);

	const reload = useCallback(() => {
		call("fonts_list", {})
			.then(setFonts)
			.catch((e) => toast.error(message(e)));
		call("packs_list", {})
			.then(setPacks)
			.catch((e) => toast.error(message(e)));
	}, [message]);

	useEffect(() => {
		reload();
		call("symbols_status", { refresh: false })
			.then(setSymbols)
			.catch(() => {});
		// Al cerrar, si algo cambió, se rehacen las miniaturas viejas.
		return () => {
			if (touched.current) void rebuildThumbnails();
		};
	}, [reload]);

	/** Corre una acción marcando qué botón está ocupado. */
	const runBusy = async (key: string, f: () => Promise<void>) => {
		setBusy(key);
		try {
			await f();
			touched.current = true;
			reload();
		} catch (e) {
			toast.error(message(e));
		} finally {
			setBusy(null);
		}
	};

	const importFonts = () =>
		runBusy("letra", async () => {
			const filePaths = await openForImport({
				multiple: true,
				filters: [{ name: t("Letras"), extensions: ["ttf", "otf"] }],
			});
			if (!filePaths) return;
			for (const path of filePaths) await call("font_import", { path });
			useUi.getState().anunciar(t("{n} letras importadas", { n: filePaths.length }));
		});

	const importPack = (folder: boolean) =>
		runBusy("pack", async () => {
			// Android no tiene selector de carpetas: el pack se importa en ZIP.
			const asksFolder = folder && !(await isMobile());
			const filePaths = await openForImport(
				asksFolder
					? { directory: true, multiple: false }
					: { multiple: false, filters: [{ name: t("Pack de marcos"), extensions: ["zip"] }] },
			);
			const path = filePaths?.[0];
			if (!path) return;
			const p = await call("pack_import", { path: path });
			useUi.getState().anunciar(t("Pack «{nombre}» importado", { nombre: p.nombre }));
		});

	const refreshSymbols = async () => {
		setBusy("simbolos");
		try {
			setSymbols(await call("symbols_status", { refresh: true }));
			touched.current = true;
		} catch (e) {
			toast.error(message(e));
		} finally {
			setBusy(null);
		}
	};

	const date = symbols?.fecha
		? new Date(symbols.fecha).toLocaleDateString(localeOf(lang), {
				day: "numeric",
				month: "long",
				year: "numeric",
			})
		: null;

	return (
		<AdaptiveDialog className="flex h-[min(80vh,620px)] flex-col sm:max-w-2xl">
			<DialogHeader>
				<DialogTitle>{t("Letras, marcos y símbolos")}</DialogTitle>
				{/* De lado, el alto es para las listas. */}
				<DialogDescription className="text-xs landscape:[[data-formato=movil]_&]:sr-only">
					{t(
						"Lo que usa el editor para pintar las cartas. Lo de la casa siempre está; aquí se añade lo tuyo.",
					)}
				</DialogDescription>
			</DialogHeader>
			<Tabs defaultValue="letras" className="flex min-h-0 flex-1 flex-col">
				<TabsList>
					<TabsTrigger value="letras" className="text-xs">
						{t("Letras")}
					</TabsTrigger>
					<TabsTrigger value="packs" className="text-xs">
						{t("Packs de marcos")}
					</TabsTrigger>
					<TabsTrigger value="simbolos" className="text-xs">
						{t("Símbolos")}
					</TabsTrigger>
				</TabsList>

				<TabsContent value="letras" className="flex min-h-0 flex-1 flex-col gap-2.5">
					<div className="flex flex-wrap items-center gap-2.5">
						<p className="min-w-48 flex-1 text-xs text-muted-foreground">
							{t(
								"De la casa: Spectral (título y reglas) y Montserrat (pie). Importa .ttf u .otf para usarlas en una colección.",
							)}
						</p>
						<Button size="sm" variant="outline" onClick={importFonts} disabled={busy !== null}>
							{busy === "letra" ? (
								<Icon icon="lucide:loader-2" className="animate-spin" />
							) : (
								<Icon icon="lucide:type" />
							)}
							{t("Importar letras…")}
						</Button>
					</div>
					<ScrollArea className="min-h-0 flex-1 rounded-md border">
						<FreeFonts
							ocupado={busy}
							descargar={(id) =>
								runBusy(`libre-${id}`, () =>
									call("font_free_download", { id }).then((l) => {
										useUi.getState().anunciar(t("Letra «{n}» descargada", { n: l.familia }));
									}),
								)
							}
							version={fonts}
						/>
						<div className="border-y bg-muted/40 px-3 py-1.5 text-[10px] font-semibold tracking-wider text-muted-foreground uppercase">
							{t("Tus letras")}
						</div>
						<ul className="flex flex-col divide-y">
							{fonts === null && (
								<Icon
									icon="lucide:loader-2"
									className="m-3 size-4 animate-spin text-muted-foreground"
								/>
							)}
							{fonts?.length === 0 && (
								<li className="p-3 text-xs text-muted-foreground">
									{t("No has importado ninguna letra.")}
								</li>
							)}
							{fonts?.map((l) => (
								<li key={l.id} className="flex items-center gap-2.5 px-3 py-2">
									<div className="min-w-0 flex-1">
										<div className="truncate text-xs font-medium">{l.familias.join(", ")}</div>
										<div className="font-mono text-[10px] text-muted-foreground">
											{l.id.slice(0, 12)} · {kb(l.bytes)}
										</div>
									</div>
									<WithTooltip content={t("Las cartas que la usen pasarán a la letra del pack.")}>
										<Button
											size="sm"
											variant="ghost"
											aria-label={t("Quitar letra")}
											disabled={busy !== null}
											onClick={() =>
												runBusy(l.id, () => call("font_remove", { id: l.id }).then(() => {}))
											}
										>
											<Icon icon="lucide:trash-2" />
										</Button>
									</WithTooltip>
									{/* Con el dedo no hay tooltip: el «ⓘ» dice lo mismo. */}
									<TouchHelp>{t("Las cartas que la usen pasarán a la letra del pack.")}</TouchHelp>
								</li>
							))}
						</ul>
					</ScrollArea>
				</TabsContent>

				<TabsContent value="packs" className="flex min-h-0 flex-1 flex-col gap-2.5">
					<div className="flex flex-wrap items-center gap-1.5">
						<p className="min-w-48 flex-1 text-xs text-muted-foreground">
							{t("Un pack es una carpeta (o un .zip) con su pack.json y sus capas en SVG.")}
						</p>
						{/* En Android no hay selector de carpetas: se importa el ZIP. */}
						{!mobile && (
							<Button
								size="sm"
								variant="outline"
								onClick={() => importPack(true)}
								disabled={busy !== null}
							>
								{busy === "pack" ? (
									<Icon icon="lucide:loader-2" className="animate-spin" />
								) : (
									<Icon icon="lucide:folder-open" />
								)}
								{t("Carpeta…")}
							</Button>
						)}
						<Button
							size="sm"
							variant="outline"
							onClick={() => importPack(false)}
							disabled={busy !== null}
						>
							<Icon icon="lucide:package" />
							{t(".zip…")}
						</Button>
					</div>
					<ScrollArea className="min-h-0 flex-1 rounded-md border">
						<ul className="flex flex-col divide-y">
							{packs === null && (
								<Icon
									icon="lucide:loader-2"
									className="m-3 size-4 animate-spin text-muted-foreground"
								/>
							)}
							{packs !== null && !packs.some((p) => p.id === ORIGINAL_ID) && (
								<OriginalsRow alTerminar={reload} />
							)}
							{packs !== null && <DownloadableRows alTerminar={reload} />}
							{packs?.map((p) => (
								<li key={p.id} className="flex items-center gap-2.5 px-3 py-2">
									<div className="min-w-0 flex-1">
										<div className="truncate text-xs font-medium">
											{p.importado ? p.nombre : t("Tapete (de la casa)")}
										</div>
										<div className="truncate text-[10px] text-muted-foreground">
											{t("Estilos: {estilos}", {
												estilos: p.estilos
													.map((e) => {
														const known = STYLES.find((x) => x.valor === e);
														return known ? t(known.etiqueta) : e;
													})
													.join(", "),
											})}
										</div>
									</div>
									{p.importado && (
										<WithTooltip content={t("Las cartas que lo usen pasarán al pack de la casa.")}>
											<Button
												size="sm"
												variant="ghost"
												aria-label={t("Quitar pack")}
												disabled={busy !== null}
												onClick={() =>
													runBusy(p.id, async () => {
														await call("pack_remove", { id: p.id });
														// Uno descargable (Balatro) vuelve a ofrecerse para bajarlo.
														await useDownloadablePacks.getState().cargar();
													})
												}
											>
												<Icon icon="lucide:trash-2" />
											</Button>
										</WithTooltip>
									)}
									{p.importado && (
										<TouchHelp>{t("Las cartas que lo usen pasarán al pack de la casa.")}</TouchHelp>
									)}
								</li>
							))}
						</ul>
					</ScrollArea>
				</TabsContent>

				<TabsContent value="simbolos" className="flex flex-col gap-2.5">
					<p className="text-xs text-muted-foreground">
						{t(
							"Los símbolos de maná y de reglas vienen de Scryfall: se descargan la primera vez y se renuevan cada mes.",
						)}
					</p>
					<div className="flex items-center gap-2.5 rounded-md border p-3">
						<div className="flex-1 text-xs">
							{symbols === null ? (
								<Icon
									icon="lucide:loader-2"
									className="size-4 animate-spin text-muted-foreground"
								/>
							) : symbols.cargados === 0 ? (
								t("No hay símbolos: hace falta conexión para descargarlos.")
							) : (
								<>
									<div className="font-medium">{t("{n} símbolos", { n: symbols.cargados })}</div>
									{date && (
										<div className="text-[11px] text-muted-foreground">
											{t("Descargados el {fecha}", { fecha: date })}
										</div>
									)}
								</>
							)}
						</div>
						<Button size="sm" variant="outline" onClick={refreshSymbols} disabled={busy !== null}>
							{busy === "simbolos" ? (
								<Icon icon="lucide:loader-2" className="animate-spin" />
							) : (
								<Icon icon="lucide:refresh-cw" />
							)}
							{t("Descargar de nuevo")}
						</Button>
					</div>
				</TabsContent>
			</Tabs>
		</AdaptiveDialog>
	);
}

/** Los marcos «Original» sin descargar: qué son y el botón para bajarlos. */
export function OriginalsRow({ alTerminar: onFinished }: { alTerminar: () => void }) {
	const { t, mensaje: message } = useLang();
	const { info, progreso: progress, cargar: load, descargar: download } = useOriginalFrames();
	useEffect(() => {
		if (!info) void load();
	}, [info, load]);
	return (
		<li className="flex flex-col gap-2 px-3 py-2">
			<div className="flex items-center gap-2.5">
				<div className="min-w-0 flex-1">
					<div className="truncate text-xs font-medium">{t("Original (Card Conjurer)")}</div>
					<div className="text-[10px] text-muted-foreground">
						{t(
							"Marcos de imagen para Despejado, Extendido y Clásico (unos 37 MB). Se descargan de GitHub la primera vez.",
						)}
					</div>
				</div>
				<Button
					size="sm"
					variant="outline"
					disabled={progress !== null}
					onClick={() =>
						download()
							.then(onFinished)
							.catch((e) => toast.error(message(e)))
					}
				>
					{progress ? (
						<Icon icon="lucide:loader-2" className="animate-spin" />
					) : (
						<Icon icon="lucide:download" />
					)}
					{t("Descargar")}
				</Button>
			</div>
			{progress && <Progress value={(progress.hechas * 100) / Math.max(1, progress.total)} />}
		</li>
	);
}

/** Los packs descargables (Balatro): bajarlos y, ya bajados, su contenido extra. */
export function DownloadableRows({ alTerminar: onFinished }: { alTerminar: () => void }) {
	const { t, mensaje: message } = useLang();
	const {
		lista: list,
		progreso: progress,
		cargar: load,
		descargar: download,
	} = useDownloadablePacks();
	const [isOpen, setIsOpen] = useState<string | null>(null);
	useEffect(() => {
		if (!list) void load();
	}, [list, load]);
	return (
		<>
			{(list ?? []).map((d) => (
				<li key={d.id} className="flex flex-col gap-2 px-3 py-2">
					<div className="flex items-center gap-2.5">
						<div className="min-w-0 flex-1">
							<div className="truncate text-xs font-medium">{d.nombre}</div>
							<div className="text-[10px] text-muted-foreground">
								{d.listo
									? t(
											"Descargado: {n} imágenes extra (reversos, fichas, tierras y cartas hechas).",
											{
												n: d.extras.length,
											},
										)
									: t("Pack descargable (unos 45 MB con sus extras). Se descarga de GitHub.")}
							</div>
						</div>
						{d.listo ? (
							<Button
								size="sm"
								variant={isOpen === d.id ? "secondary" : "outline"}
								onClick={() => setIsOpen(isOpen === d.id ? null : d.id)}
							>
								<Icon icon="lucide:images" />
								{t("Contenido")}
							</Button>
						) : (
							<Button
								size="sm"
								variant="outline"
								disabled={progress !== null}
								onClick={() =>
									download(d.id)
										.then(onFinished)
										.catch((e) => toast.error(message(e)))
								}
							>
								{progress?.id === d.id ? (
									<Icon icon="lucide:loader-2" className="animate-spin" />
								) : (
									<Icon icon="lucide:download" />
								)}
								{t("Descargar")}
							</Button>
						)}
					</div>
					{progress?.id === d.id && (
						<Progress value={(progress.hechas * 100) / Math.max(1, progress.total)} />
					)}
					{isOpen === d.id && d.listo && <PackContent pack={d} />}
				</li>
			))}
		</>
	);
}

const EXTRA_TYPES: { valor: ExtraKind; etiqueta: string }[] = [
	{ valor: "reverso", etiqueta: markForTranslation("Reversos") },
	{ valor: "ficha", etiqueta: markForTranslation("Fichas") },
	{ valor: "tierra", etiqueta: markForTranslation("Tierras básicas") },
	{ valor: "carta", etiqueta: markForTranslation("Cartas hechas") },
];

/** Las imágenes extra de un pack, para ponerlas de reverso o añadirlas al deck. */
function PackContent({ pack }: { pack: DownloadablePackInfo }) {
	const { t, mensaje: message } = useLang();
	const [typeValue, setTypeValue] = useState<ExtraKind>("reverso");
	const [picked, setPicked] = useState<number | null>(null);
	const hasDeck = useDeck((s) => s.deck !== null);
	const extras = pack.extras
		.map((e, i) => ({ ...e, indice: i }))
		.filter((e) => e.tipo === typeValue);
	const current = picked !== null ? pack.extras[picked] : null;
	const applyExtra = async (usage: "reverso" | "carta") => {
		if (!current) return;
		try {
			const img = await call("pack_extra_use", { id: pack.id, path: current.ruta });
			if (usage === "reverso") {
				useDeck.getState().aplicar(() => ({ defaultBack: img }));
				useUi.getState().anunciar(t("Reverso del deck cambiado"));
			} else {
				useDeck.getState().setCartas((c) => insertCards(c, [customCard(img, current.nombre)]));
				useUi.getState().anunciar(t("«{nombre}» añadida al deck", { nombre: current.nombre }));
			}
		} catch (e) {
			toast.error(message(e));
		}
	};
	return (
		<div className="flex flex-col gap-2 rounded-md border bg-muted/30 p-2">
			<div className="flex flex-wrap gap-1">
				{EXTRA_TYPES.map((x) => (
					<Button
						key={x.valor}
						size="xs"
						variant={typeValue === x.valor ? "secondary" : "ghost"}
						onClick={() => {
							setTypeValue(x.valor);
							setPicked(null);
						}}
					>
						{t(x.etiqueta)} ({pack.extras.filter((e) => e.tipo === x.valor).length})
					</Button>
				))}
			</div>
			<div className="grid grid-cols-[repeat(auto-fill,minmax(64px,1fr))] gap-1.5 p-1">
				{extras.map((e) => (
					<WithTooltip key={e.indice} content={e.nombre}>
						<button
							type="button"
							onClick={() => setPicked(e.indice)}
							className={cn(
								"overflow-hidden rounded-[6%] ring-offset-1 transition-shadow",
								picked === e.indice ? "ring-2 ring-primary" : "hover:ring-1 hover:ring-border",
							)}
						>
							<img
								src={extraUrl(pack.id, e.indice)}
								alt=""
								loading="lazy"
								decoding="async"
								className="aspect-[63/88] w-full object-cover"
							/>
						</button>
					</WithTooltip>
				))}
			</div>
			{/* El nombre de la imagen va en un tooltip, que con el dedo no sale: la
			    elegida lo dice aquí. */}
			{current && (
				<p className="hidden truncate text-[11px] text-muted-foreground [[data-tactil]_&]:block">
					{current.nombre}
				</p>
			)}
			<div className="flex flex-wrap items-center justify-end gap-1.5">
				{!hasDeck && (
					<span className="mr-auto text-[11px] text-muted-foreground">
						{t("Abre un deck para usarlas.")}
					</span>
				)}
				<Button
					size="sm"
					variant="outline"
					disabled={!current || !hasDeck}
					onClick={() => applyExtra("reverso")}
				>
					<Icon icon="lucide:square-stack" />
					{t("Usar como reverso del deck")}
				</Button>
				<Button size="sm" disabled={!current || !hasDeck} onClick={() => applyExtra("carta")}>
					<Icon icon="lucide:plus" />
					{t("Añadir al deck")}
				</Button>
			</div>
		</div>
	);
}

/** Las muestras de cada letra libre (su nombre escrito con ella). */
const SAMPLES = import.meta.glob<string>("@/assets/fonts/*.png", {
	eager: true,
	query: "?url",
	import: "default",
});
const sample = (id: string) =>
	Object.entries(SAMPLES).find(([path]) => path.endsWith(`/${id}.png`))?.[1];

/**
 * El catálogo de **letras libres** (OFL, de Google Fonts): de título, de
 * aire clásico, medieval o de fantasía, y de reglas, legibles y sin trazos
 * finos. Rust las descarga de una versión fija y las importa como las tuyas.
 */
function FreeFonts({
	ocupado: busy,
	descargar: download,
	version,
}: {
	ocupado: string | null;
	descargar: (id: string) => void;
	/** Cambia cuando cambian las letras importadas: se relee el catálogo. */
	version: unknown;
}) {
	const { t } = useLang();
	const [list, setList] = useState<FreeFont[] | null>(null);
	useEffect(() => {
		void version;
		call("fonts_free_list", {})
			.then(setList)
			.catch(() => setList([]));
	}, [version]);
	if (!list || list.length === 0) return null;
	const groups: { titulo: string; letras: FreeFont[] }[] = [
		{ titulo: t("Para el título"), letras: list.filter((l) => l.uso !== "reglas") },
		{ titulo: t("Para las reglas"), letras: list.filter((l) => l.uso === "reglas") },
	];
	return (
		<div className="flex flex-col">
			<p className="px-3 pt-2.5 pb-1.5 text-[11px] text-muted-foreground">
				{t(
					"Letras libres (licencia OFL) para descargar. Se usan en las colecciones como cualquier letra tuya.",
				)}
			</p>
			{groups.map((g) => (
				<div key={g.titulo} className="flex flex-col">
					<div className="border-y bg-muted/40 px-3 py-1.5 text-[10px] font-semibold tracking-wider text-muted-foreground uppercase">
						{g.titulo}
					</div>
					<ul className="flex flex-col divide-y">
						{g.letras.map((l) => {
							const src = sample(l.id);
							return (
								<li key={l.id} className="flex items-center gap-2.5 px-3 py-2">
									<div className="flex min-w-0 flex-1 flex-col gap-1">
										{src ? (
											<img
												src={src}
												alt={l.familia}
												className="h-5 max-w-full self-start object-contain object-left dark:invert"
											/>
										) : (
											<span className="text-xs font-medium">{l.familia}</span>
										)}
										<span className="text-[10px] text-muted-foreground">
											{[
												l.uso === "ambos" ? t("También para las reglas") : null,
												!l.cursiva ? t("Sin cursiva") : null,
												kb(l.bytes),
											]
												.filter(Boolean)
												.join(" · ")}
										</span>
									</div>
									{l.descargada ? (
										<span className="flex items-center gap-1 text-[11px] text-muted-foreground">
											<Icon icon="lucide:check" className="size-3.5" />
											{t("Descargada")}
										</span>
									) : (
										<Button
											size="sm"
											variant="outline"
											disabled={busy !== null}
											onClick={() => download(l.id)}
										>
											{busy === `libre-${l.id}` ? (
												<Icon icon="lucide:loader-2" className="animate-spin" />
											) : (
												<Icon icon="lucide:download" />
											)}
											{t("Descargar")}
										</Button>
									)}
								</li>
							);
						})}
					</ul>
				</div>
			))}
		</div>
	);
}
