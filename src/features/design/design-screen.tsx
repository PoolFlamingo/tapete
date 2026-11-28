import { useCallback, useEffect, useMemo, useRef, useState } from "react";
import { useDefaultLayout } from "react-resizable-panels";
import { toast } from "sonner";
import type { ArtFraming } from "@/bindings/ArtFraming";
import type { Collection } from "@/bindings/Collection";
import type { DesignLang } from "@/bindings/DesignLang";
import type { PackInfo } from "@/bindings/PackInfo";
import { ConfirmDialog } from "@/components/confirm";
import { Icon } from "@/components/icon";
import { useLang } from "@/components/language-provider";
import { MENU_SHEET_CLASSES, MenuRow, MenuSheet, SheetHeader } from "@/components/menu-sheet";
import { Sheet } from "@/components/sheet";
import { Button } from "@/components/ui/button";
import { Checkbox } from "@/components/ui/checkbox";
import { Dialog } from "@/components/ui/dialog";
import { ResizableHandle, ResizablePanel, ResizablePanelGroup } from "@/components/ui/resizable";
import { WithTooltip } from "@/components/ui/with-tooltip";
import { WithHelp } from "@/components/with-help";
import { SaveIndicator } from "@/features/shell/save-indicator";
import { newId } from "@/lib/deck-ops";
import { useFormFactor } from "@/lib/form-factor";
import { call } from "@/lib/ipc";
import { useDeckName } from "@/lib/use-deck-name";
import { cn } from "@/lib/utils";
import { useDeck } from "@/stores/deck-store";
import { useEditing } from "@/stores/editing-store";
import { useUi } from "@/stores/ui-store";
import { CardList, nameOf } from "./card-list";
import { DesignPreview } from "./design-preview";
import { useDownloadablePacks } from "./downloadable-packs";
import { Form } from "./form";
import { groupCards, neighbor, withVariant } from "./groups";
import { cardColumnWidth, cardHeight } from "./height";
import { MissingPacksNotice } from "./missing-packs-notice";
import { useOriginalFrames } from "./original-frames";
import { renumber, setDesignLanguage } from "./renumber";
import { useDraft } from "./use-draft";
import { useSummary } from "./use-summary";
import { useVisibleHeight } from "./use-visible-height";

/** El «ⓘ» junto a un botón, del alto del botón con el dedo. */
const LARGE_HELP = "[[data-tactil]_&]:size-10";

/** Las asas de los paneles: más gruesas con el dedo (el borde de 1 px no se agarra). */
const TOUCH_HANDLE =
	"[[data-tactil]_&]:w-2 [[data-tactil]_&>div]:h-8 [[data-tactil]_&>div]:w-5 [[data-tactil]_&_svg]:size-4";

/**
 * **Diseñar**: la tercera vista. A la izquierda las cartas del deck y su
 * estado; en el centro la carta tal como saldrá (pintada por Rust); a la
 * derecha el formulario. `Alt+←/→` pasa de carta (y, si se elige, de copia:
 * cada copia de una carta puede llevar su propio diseño).
 *
 * Una sola pantalla que cambia con el formato. En una tableta estrecha la
 * lista de cartas pasa a una hoja (no caben tres paneles). En el móvil son las
 * mismas piezas y las mismas opciones, repartidas de otra manera: de pie, la
 * carta arriba y el formulario debajo; de lado, la carta a toda la altura y el
 * formulario a su derecha; y lo de la barra de herramientas, en el «⋯».
 */
export function DesignScreen() {
	const { t, mensaje: message } = useLang();
	const cards = useDeck((s) => s.deck?.cards);
	const lang = useDeck((s) => s.deck?.settings.designLang ?? "es");
	const deckId = useDeck((s) => s.deck?.id);
	const rawDeckName = useDeck((s) => s.deck?.name ?? "");
	const displayDeckName = useDeckName();
	// El idioma de la vista es el del deck: lo que se ve aquí es lo que sale
	// en el PDF.
	// Sube al acabar de cambiar de idioma: si se bajaron letras (japonés,
	// coreano, chino), la vista previa se vuelve a pedir.
	const [fontsVersion, setFontsVersion] = useState(0);
	const setLang = (l: DesignLang) =>
		void setDesignLanguage(l, t, message).then(() => setFontsVersion((v) => v + 1));
	const designing = useUi((s) => s.disenando);
	const { tamano: sizeClass, tactil: isTouch, horizontal } = useFormFactor();
	const mobile = sizeClass === "movil";
	// Tres paneles solo caben en escritorio; en la tableta la lista sube en una hoja.
	// Tableta solo con el dedo (como `app-shell`): una ventana de escritorio de
	// 960–1023 px con ratón da «tableta» por el ancho y no debe cambiar.
	const listInSheet = mobile || (sizeClass === "tableta" && isTouch);
	const [listOpen, setListOpen] = useState(false);
	const [moreOpen, setMoreOpen] = useState(false);
	const layout = useDefaultLayout({
		id: listInSheet ? "proxybuilder.paneles.disenar2" : "proxybuilder.paneles.disenar",
		storage: localStorage,
	});
	const { ref: mobileRef, alto: height, escribiendo: typing } = useVisibleHeight(mobile);
	const groups = useMemo(() => groupCards(cards ?? []), [cards]);
	const group = useMemo(
		() => groups.find((g) => g.cartas.some((c) => c.id === designing)) ?? null,
		[groups, designing],
	);
	const [face, setFace] = useState(0);
	const [onlyThis, setOnlyThis] = useState(false);
	const [collections, setCollections] = useState<Collection[]>([]);
	const [packs, setPacks] = useState<PackInfo[]>([]);
	const [symbols, setSymbols] = useState<number | null>(null);
	const resources = useMemo(
		() => ({ colecciones: collections, packs, simbolos: symbols, versionLetras: fontsVersion }),
		[collections, packs, symbols, fontsVersion],
	);
	const byCopies = useUi((s) => s.disenarCopias);
	// La copia que se diseña es la carta que dice `disenando`.
	const copy = Math.max(0, group?.cartas.findIndex((c) => c.id === designing) ?? 0);
	const b = useDraft(group, face, lang, copy, resources);
	const summary = useSummary(b.design, face, lang);
	const dialog = useUi((s) => s.dialogo);

	// Colecciones y packs (se releen al cerrar sus diálogos y al descargar los
	// marcos originales).
	const originalsVersion = useOriginalFrames((s) => s.version);
	const downloadablesVersion = useDownloadablePacks((s) => s.version);
	useEffect(() => {
		void downloadablesVersion;
		call("collection_list", {})
			.then(setCollections)
			.catch(() => {});
		call("packs_list", {})
			.then(setPacks)
			.catch(() => {});
	}, [dialog, originalsVersion, downloadablesVersion]);

	// La primera vez, los símbolos de maná (se descargan si no están).
	useEffect(() => {
		call("symbols_status", { refresh: false })
			.then((s) => {
				// Recién descargados: la vista se pinta otra vez con ellos.
				setSymbols(s.fecha);
				if (s.cargados === 0)
					toast.warning(t("Sin símbolos de maná: hace falta conexión la primera vez."));
			})
			.catch(() => {});
	}, [t]);

	// Al cambiar de carta, cara 0.
	useEffect(() => {
		setFace(0);
		// Con las copias por separado, lo que se guarda es solo la copia de ahora.
		setOnlyThis(useUi.getState().disenarCopias);
	}, [group?.clave]);

	const eligible = useMemo(() => groups.filter((g) => g.vinculada), [groups]);
	// Sin carta elegida (se entra por la barra), la primera que se puede diseñar.
	useEffect(() => {
		if (!group && eligible[0]?.cartas[0]) useUi.getState().disenar(eligible[0].cartas[0].id);
	}, [group, eligible]);
	const go = useCallback(
		(id: string) => {
			// Dentro de la misma carta es otra copia: se guarda solo esa.
			if (group?.cartas.some((c) => c.id === id)) setOnlyThis(true);
			useUi.getState().disenar(id);
		},
		[group],
	);
	// Pasar a la carta de al lado sin más: solo tras guardar («Guardar y
	// siguiente»).
	const advance = useCallback(
		(dir: 1 | -1) => {
			const id = neighbor(eligible, designing, dir, byCopies);
			if (id) go(id);
		},
		[eligible, designing, byCopies, go],
	);

	// Lo que se hará, tras guardar o descartar, si se sale de una carta con
	// cambios sin guardar.
	const [pending, setPending] = useState<(() => void) | null>(null);
	const jumpTo = (id: string) => {
		if (b.cambiado) return setPending(() => () => go(id));
		go(id);
	};
	// Las flechas (la barra y Alt+←/→) también preguntan.
	const advanceWithWarning = useCallback(
		(dir: 1 | -1) => {
			const id = neighbor(eligible, designing, dir, byCopies);
			if (!id) return;
			if (b.cambiado) setPending(() => () => go(id));
			else go(id);
		},
		[eligible, designing, byCopies, go, b.cambiado],
	);
	useEffect(() => {
		const onKey = (e: KeyboardEvent) => {
			if (!e.altKey) return;
			if (e.key === "ArrowRight") advanceWithWarning(1);
			if (e.key === "ArrowLeft") advanceWithWarning(-1);
		};
		window.addEventListener("keydown", onKey);
		return () => window.removeEventListener("keydown", onKey);
	}, [advanceWithWarning]);

	// Guarda la carta (y las copias que toque); `false` si no se pudo.
	const saveCard = async () => {
		const ok = await b.guardar(!onlyThis);
		if (ok) useUi.getState().anunciar(t("Diseño guardado"));
		return ok;
	};
	const save = async (next: boolean) => {
		if ((await saveCard()) && next) advance(1);
	};
	// Con cambios sin guardar, las demás pantallas (cambiar de vista, cerrar la
	// app) saben guardar esta carta por aquí.
	const saveNow = useRef<() => Promise<boolean>>(async () => false);
	saveNow.current = saveCard;
	const hasChanges = b.cambiado;
	useEffect(() => {
		if (!hasChanges) return;
		useEditing.getState().poner({ guardar: () => saveNow.current() });
		return () => useEditing.getState().poner(null);
	}, [hasChanges]);

	// La segunda parte de una aventura o una flip enseña la ilustración de la
	// primera: moverla es mover esa.
	const artFace = summary?.artePropio === false ? 0 : face;
	const framing = (framing: ArtFraming) =>
		b.cambiar((d) => {
			const art = d.faces[artFace]?.art;
			if (!art) return d;
			return {
				...d,
				faces: d.faces.map((x, i) => (i === artFace ? { ...x, art: { ...art, framing } } : x)),
			};
		});

	// Otra copia de la carta con el diseño de esta, marcada como variante de
	// diseño (se imprime, pero no cuenta para el mazo), y a diseñarla.
	const createVariant = async () => {
		const current = group?.cartas[copy];
		if (!current) return;
		// Lo que se lleva hecho se guarda antes, para que la variante parta de ello.
		if (b.cambiado && !(await b.guardar(false))) return;
		const id = newId();
		useDeck.getState().setCartas((cs) => withVariant(cs, current.id, id));
		setOnlyThis(true);
		useUi.getState().disenar(id);
		useUi
			.getState()
			.anunciar(t("Variante creada (copia {n})", { n: (group?.cartas.length ?? 0) + 1 }));
	};

	const copies = group?.cartas.length ?? 0;
	const hasDesign = !!group?.cartas[copy]?.design;
	const currentName = group ? nameOf(group, lang, t("Carta sin nombre")) : t("Cartas del deck");

	// Las piezas que en escritorio van en el pie del formulario y en el móvil
	// en la hoja «Esta carta».
	const copiesRow = group && (
		<div className="flex flex-wrap items-center gap-1.5">
			{copies > 1 && (
				<>
					<span className="text-xs text-muted-foreground">{t("Copia:")}</span>
					{group.cartas.map((c, i) => (
						<Button
							key={c.id}
							size="sm"
							variant={i === copy ? "secondary" : "ghost"}
							className="h-6 min-w-6 px-1.5"
							onClick={() => {
								if (i === copy) return;
								setMoreOpen(false);
								jumpTo(c.id);
							}}
							aria-label={t("Copia {n}", { n: i + 1 })}
							aria-pressed={i === copy}
						>
							{i + 1}
						</Button>
					))}
				</>
			)}
			<WithHelp
				className={cn(!mobile && "[[data-tactil]_&]:ml-auto")}
				claseAyuda={LARGE_HELP}
				content={t(
					"Añade otra copia de esta carta con una copia de este diseño, marcada como variante de diseño: se imprime pero no cuenta para el mazo. Antes se guarda lo que llevas hecho.",
				)}
			>
				<Button
					size="sm"
					variant="outline"
					className={cn(!mobile && "ml-auto")}
					onClick={() => {
						setMoreOpen(false);
						void createVariant();
					}}
					disabled={b.guardando}
				>
					<Icon icon="lucide:copy-plus" />
					{t("Crear variante")}
				</Button>
			</WithHelp>
		</div>
	);
	const copyOptions = copies > 1 && (
		<>
			<label className="flex items-center gap-2 text-xs">
				<Checkbox checked={onlyThis} onCheckedChange={(v) => setOnlyThis(v === true)} />
				{t("Solo esta copia (hay {n})", { n: copies })}
			</label>
			<label className="flex items-center gap-2 text-xs">
				<Checkbox
					checked={byCopies}
					onCheckedChange={(v) => {
						useUi.getState().setPreferencia("disenarCopias", v === true);
						setOnlyThis(v === true);
					}}
				/>
				{t("Recorrer también las copias con las flechas")}
			</label>
		</>
	);
	const removeButton = hasDesign && (
		<WithHelp claseAyuda={LARGE_HELP} content={t("Quita el diseño y deja la carta como estaba.")}>
			<Button
				size="sm"
				variant="ghost"
				onClick={() => {
					setMoreOpen(false);
					b.quitar(!onlyThis);
				}}
			>
				<Icon icon="lucide:trash-2" />
				{t("Quitar diseño")}
			</Button>
		</WithHelp>
	);
	const discardButton = (
		<WithTooltip content={t("Descartar los cambios")}>
			<Button
				size="sm"
				variant="ghost"
				onClick={b.descartar}
				disabled={!b.cambiado}
				aria-label={t("Descartar los cambios")}
			>
				<Icon icon="lucide:undo-2" />
			</Button>
		</WithTooltip>
	);
	const saveButtons = (
		<>
			<Button
				size="sm"
				variant="outline"
				className={cn(mobile && "flex-1")}
				onClick={() => save(false)}
				disabled={b.guardando}
			>
				{b.guardando ? (
					<Icon icon="lucide:loader-2" className="animate-spin" />
				) : (
					<Icon icon="lucide:save" />
				)}
				{t("Guardar")}
			</Button>
			<Button
				size="sm"
				className={cn(mobile && "flex-1")}
				onClick={() => save(true)}
				disabled={b.guardando}
			>
				{t("Guardar y siguiente")}
			</Button>
		</>
	);

	const designPreview = (
		<div className="flex h-full min-h-0 flex-col">
			<MissingPacksNotice deckId={deckId} className="m-2.5 mb-0 shrink-0" />
			<div className="min-h-0 flex-1">
				<DesignPreview
					design={b.design}
					huella={b.huella}
					alDia={b.alDia}
					recursos={resources}
					avisos={b.avisos}
					lang={lang}
					setLang={setLang}
					cara={face}
					setCara={setFace}
					caraArte={artFace}
					onEncuadre={framing}
					cargando={b.cargando}
					carasImpresas={summary?.carasImpresas ?? 1}
					compacta={mobile}
				/>
			</div>
		</div>
	);
	const noCard = (
		<div className="flex h-full items-center justify-center p-6 text-center text-xs text-muted-foreground">
			{b.cargando ? (
				<Icon icon="lucide:loader-2" className="size-5 animate-spin" />
			) : (
				t("Elige una carta de la lista para diseñarla.")
			)}
		</div>
	);

	// Lo que se abre encima: la pregunta de salir con cambios y las hojas.
	const overlay = (
		<>
			<Dialog open={listOpen} onOpenChange={setListOpen}>
				{listOpen && (
					<Sheet
						lado={mobile ? "abajo" : "derecha"}
						className={cn(MENU_SHEET_CLASSES, mobile && "h-[85dvh]")}
					>
						<SheetHeader
							titulo={t("Cartas del deck")}
							descripcion={t("Elige la carta que quieres diseñar.")}
						/>
						<div className="min-h-0 flex-1 p-3 pb-[max(0.75rem,env(safe-area-inset-bottom))]">
							<CardList
								grupos={groups}
								elegido={group?.clave ?? null}
								onElegir={(g) => {
									setListOpen(false);
									if (g.cartas[0]) jumpTo(g.cartas[0].id);
								}}
							/>
						</div>
					</Sheet>
				)}
			</Dialog>
			{/* Móvil: lo de la barra de herramientas del escritorio y las copias de la carta. */}
			<MenuSheet
				abierta={moreOpen}
				onCerrar={() => setMoreOpen(false)}
				titulo={t("Opciones de la carta")}
				sinRelleno
			>
				{b.design && (
					<div className="flex flex-col gap-3 border-b px-4 pt-2 pb-3">
						{copiesRow}
						{copyOptions}
						{removeButton && <div className="flex items-center gap-1">{removeButton}</div>}
					</div>
				)}
				<span className="px-4 pt-3 pb-1 text-[10px] font-semibold tracking-widest text-muted-foreground uppercase">
					{t("Todo el deck")}
				</span>
				<MenuRow
					icono="lucide:hash"
					texto={t("Renumerar")}
					detalle={t(
						"Vuelve a numerar las cartas por el orden del deck (las escritas a mano no cambian).",
					)}
					onClick={() => renumber(t, message)}
					disabled={!cards?.some((c) => c.design)}
				/>
				<MenuRow
					icono="lucide:wand-2"
					texto={t("Diseñar el deck")}
					onClick={() => useUi.getState().abrir({ tipo: "disenarDeck" })}
				/>
				<MenuRow
					icono="lucide:image-down"
					texto={t("Exportar imágenes")}
					onClick={() => useUi.getState().abrir({ tipo: "exportarPng" })}
					disabled={!cards?.some((c) => c.design)}
				/>
				<MenuRow
					icono="lucide:library"
					texto={t("Colecciones")}
					onClick={() => useUi.getState().abrir({ tipo: "colecciones" })}
				/>
				<MenuRow
					icono="lucide:sliders-horizontal"
					texto={t("Letras, marcos y símbolos")}
					onClick={() => useUi.getState().abrir({ tipo: "recursosDiseno" })}
				/>
			</MenuSheet>
			<ConfirmDialog
				abierto={!!pending}
				onCerrar={() => setPending(null)}
				titulo={t("¿Descartar los cambios?")}
				descripcion={t("Hay cambios sin guardar en esta carta.")}
				accion={t("Descartar")}
				destructiva
				onConfirmar={() => {
					pending?.();
				}}
				accionAlternativa={{
					texto: t("Guardar y continuar"),
					onClick: async () => {
						const ok = await saveNow.current();
						if (ok) pending?.();
						return ok;
					},
				}}
			/>
		</>
	);

	// ── El móvil: de pie, la carta arriba; de lado, la carta a toda la altura.
	if (mobile) {
		const bar = (
			<div
				className={cn(
					"flex shrink-0 items-center gap-0.5 border-b px-1 py-0.5",
					// De lado y con el teclado, cada fila cuenta: el campo es lo primero.
					horizontal && "col-start-2 row-start-1 [[data-teclado]_&]:hidden",
				)}
				data-tutorial="disenar-barra"
			>
				<Button
					size="sm"
					variant="ghost"
					onClick={() => advanceWithWarning(-1)}
					aria-label={t("Carta anterior")}
				>
					<Icon icon="lucide:chevron-left" />
				</Button>
				<button
					type="button"
					onClick={() => setListOpen(true)}
					aria-label={t("Cartas del deck")}
					className="flex h-11 min-w-0 flex-1 items-center gap-1.5 rounded-md px-1.5 text-left outline-none focus-visible:ring-[3px] focus-visible:ring-ring/50"
				>
					<span className="flex min-w-0 flex-1 flex-col leading-tight">
						<span className="truncate text-xs font-medium">{currentName}</span>
						<span className="truncate text-[10px] text-muted-foreground">
							{displayDeckName(rawDeckName)}
						</span>
					</span>
					<Icon icon="lucide:chevron-down" className="size-4 shrink-0 text-muted-foreground" />
				</button>
				<Button
					size="sm"
					variant="ghost"
					onClick={() => advanceWithWarning(1)}
					aria-label={t("Carta siguiente")}
				>
					<Icon icon="lucide:chevron-right" />
				</Button>
				<span className="flex size-7 shrink-0 items-center justify-center">
					<SaveIndicator compacto />
				</span>
				<Button
					size="sm"
					variant="ghost"
					onClick={() => setMoreOpen(true)}
					aria-label={t("Opciones de la carta")}
				>
					<Icon icon="lucide:ellipsis" />
				</Button>
			</div>
		);
		const form = (
			<div className={cn("min-h-0 min-w-0", horizontal && "col-start-2 row-start-2")}>
				{b.design ? (
					<Form
						design={b.design}
						cambiar={b.cambiar}
						cara={face}
						setCara={setFace}
						colecciones={collections}
						packs={packs}
						onColeccion={(c) => setCollections((cs) => cs.map((x) => (x.id === c.id ? c : x)))}
						resumen={summary}
					/>
				) : (
					noCard
				)}
			</div>
		);
		// Con el teclado no se guarda: se quita para que se vea lo que se escribe.
		const footer = b.design && (
			<div
				className={cn(
					"flex shrink-0 items-center gap-1.5 border-t p-1.5 [[data-teclado]_&]:hidden",
					horizontal && "col-start-2 row-start-3",
				)}
				data-tutorial="disenar-pie"
			>
				{discardButton}
				{saveButtons}
			</div>
		);
		// Una sola rejilla para las dos orientaciones: con dos árboles, girar el
		// teléfono montaba el formulario de nuevo y volvía a la primera pestaña.
		return (
			<div ref={mobileRef} className="relative h-full">
				<div
					className={cn(
						"absolute inset-x-0 top-0 grid",
						horizontal
							? "grid-cols-[auto_minmax(0,1fr)] grid-rows-[auto_minmax(0,1fr)_auto]"
							: "grid-cols-[minmax(0,1fr)] grid-rows-[auto_auto_minmax(0,1fr)_auto]",
					)}
					style={{ height: height ?? "100%" }}
				>
					{bar}
					<div
						className={cn(
							"min-h-0 min-w-0",
							horizontal ? "col-start-1 row-span-3 row-start-1 border-r" : "border-b",
						)}
						style={
							horizontal
								? { width: height ? cardColumnWidth(height) : "45vw" }
								: { height: height ? cardHeight(height, typing) : "40vh" }
						}
					>
						{designPreview}
					</div>
					{form}
					{footer}
				</div>
				{overlay}
			</div>
		);
	}

	return (
		<div className="flex h-full flex-col">
			<div
				className="flex shrink-0 items-center gap-2 border-b px-3 py-1.5 [[data-tactil]_&]:flex-wrap"
				data-tutorial="disenar-barra"
			>
				{listInSheet && (
					<Button size="sm" variant="outline" onClick={() => setListOpen(true)}>
						<Icon icon="lucide:layers" />
						{t("Cartas del deck")}
					</Button>
				)}
				<Button
					size="sm"
					variant="ghost"
					onClick={() => advanceWithWarning(-1)}
					aria-label={t("Carta anterior")}
				>
					<Icon icon="lucide:chevron-left" />
				</Button>
				<Button
					size="sm"
					variant="ghost"
					onClick={() => advanceWithWarning(1)}
					aria-label={t("Carta siguiente")}
				>
					<Icon icon="lucide:chevron-right" />
				</Button>
				{/* Las flechas del teclado no existen con el dedo. */}
				{!isTouch && <span className="text-[11px] text-muted-foreground">Alt+← / Alt+→</span>}
				<div className="ml-auto flex items-center gap-1.5 [[data-tactil]_&]:flex-wrap">
					<WithHelp
						claseAyuda={LARGE_HELP}
						content={t(
							"Vuelve a numerar las cartas por el orden del deck (las escritas a mano no cambian).",
						)}
					>
						<Button
							size="sm"
							variant="ghost"
							onClick={() => renumber(t, message)}
							disabled={!cards?.some((c) => c.design)}
						>
							<Icon icon="lucide:hash" />
							{t("Renumerar")}
						</Button>
					</WithHelp>
					<Button
						size="sm"
						variant="ghost"
						onClick={() => useUi.getState().abrir({ tipo: "disenarDeck" })}
					>
						<Icon icon="lucide:wand-2" />
						{t("Diseñar el deck")}
					</Button>
					<Button
						size="sm"
						variant="ghost"
						onClick={() => useUi.getState().abrir({ tipo: "exportarPng" })}
						disabled={!cards?.some((c) => c.design)}
					>
						<Icon icon="lucide:image-down" />
						{t("Exportar imágenes")}
					</Button>
					<Button
						size="sm"
						variant="ghost"
						onClick={() => useUi.getState().abrir({ tipo: "colecciones" })}
					>
						{t("Colecciones")}
					</Button>
					<Button
						size="sm"
						variant="ghost"
						onClick={() => useUi.getState().abrir({ tipo: "recursosDiseno" })}
					>
						<Icon icon="lucide:sliders-horizontal" />
						{t("Letras, marcos y símbolos")}
					</Button>
				</div>
			</div>
			<ResizablePanelGroup
				key={listInSheet ? "dos" : "tres"}
				orientation="horizontal"
				defaultLayout={layout.defaultLayout}
				onLayoutChanged={layout.onLayoutChanged}
				resizeTargetMinimumSize={{ coarse: 44, fine: 10 }}
				className="min-h-0 flex-1"
			>
				{!listInSheet && (
					<>
						<ResizablePanel id="lista" defaultSize="22" minSize={220}>
							<CardList
								grupos={groups}
								elegido={group?.clave ?? null}
								onElegir={(g) => g.cartas[0] && jumpTo(g.cartas[0].id)}
							/>
						</ResizablePanel>
						<ResizableHandle withHandle className={TOUCH_HANDLE} />
					</>
				)}
				<ResizablePanel id="vista" minSize={320}>
					{designPreview}
				</ResizablePanel>
				<ResizableHandle withHandle className={TOUCH_HANDLE} />
				<ResizablePanel id="formulario" defaultSize={listInSheet ? "40" : "30"} minSize={300}>
					{b.design ? (
						<div className="flex h-full flex-col">
							<div className="min-h-0 flex-1">
								<Form
									design={b.design}
									cambiar={b.cambiar}
									cara={face}
									setCara={setFace}
									colecciones={collections}
									packs={packs}
									onColeccion={(c) =>
										setCollections((cs) => cs.map((x) => (x.id === c.id ? c : x)))
									}
									resumen={summary}
								/>
							</div>
							<div
								className="flex shrink-0 flex-col gap-2 border-t p-2.5"
								data-tutorial="disenar-pie"
							>
								{copiesRow}
								{copyOptions}
								<div className="flex items-center gap-1.5 [[data-tactil]_&]:flex-wrap">
									{removeButton}
									{discardButton}
									<div className="ml-auto flex gap-1.5">{saveButtons}</div>
								</div>
							</div>
						</div>
					) : (
						noCard
					)}
				</ResizablePanel>
			</ResizablePanelGroup>
			{overlay}
		</div>
	);
}
