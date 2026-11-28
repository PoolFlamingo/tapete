import {
	DndContext,
	type DragEndEvent,
	DragOverlay,
	type DragStartEvent,
	MouseSensor,
	PointerSensor,
	TouchSensor,
	useSensor,
	useSensors,
} from "@dnd-kit/core";
import { useCallback, useEffect, useMemo, useState } from "react";
import { toast } from "sonner";
import type { DeckCard } from "@/bindings/DeckCard";
import type { Page } from "@/bindings/Page";
import type { PrintSettings } from "@/bindings/PrintSettings";
import type { RectMm } from "@/bindings/RectMm";
import { ConfirmDialog } from "@/components/confirm";
import { NumberField } from "@/components/fields";
import { Icon } from "@/components/icon";
import { useLang } from "@/components/language-provider";
import { MenuSheet } from "@/components/menu-sheet";
import { Button } from "@/components/ui/button";
import {
	Empty,
	EmptyDescription,
	EmptyHeader,
	EmptyMedia,
	EmptyTitle,
} from "@/components/ui/empty";
import { ScrollArea } from "@/components/ui/scroll-area";
import { Toggle } from "@/components/ui/toggle";
import { ToggleGroup, ToggleGroupItem } from "@/components/ui/toggle-group";
import { WithTooltip } from "@/components/ui/with-tooltip";
import { useFormFactor } from "@/lib/form-factor";
import { encodeParams, type ThumbnailWidth, thumbnailUrl, WIDTHS } from "@/lib/image-url";
import { cn } from "@/lib/utils";
import { useDeck } from "@/stores/deck-store";
import { usePlan } from "@/stores/plan-store";
import { useUi, ZOOM_MAX, ZOOM_MIN } from "@/stores/ui-store";
import {
	addPage,
	autoArrange,
	dropOnto,
	duplicateCards,
	removeCards,
	targetIds,
} from "./card-actions";
import { useFileDrop } from "./file-drop";
import { PageView } from "./page-view";
import { ScrollRootContext } from "./visibility";
import { useTouchZoom } from "./zoom-gestures";

/** Lo que sube o baja el zoom con cada paso (botones y rueda): 5 %. */
const ZOOM_STEP = 0.05;

/**
 * Ctrl (o Cmd) + rueda sobre la vista previa: acerca o aleja de 5 en 5 y
 * deja quieto lo que hay bajo el ratón. El escuchador no es pasivo para poder
 * cancelar el zoom propio del navegador.
 */
function useWheelZoom(viewport: HTMLDivElement | null) {
	useEffect(() => {
		if (!viewport) return;
		let accumulated = 0;
		const onWheel = (e: WheelEvent) => {
			if (!(e.ctrlKey || e.metaKey)) return;
			e.preventDefault();
			// Ratón: un golpe de rueda es un paso. Panel táctil: se acumula.
			accumulated += e.deltaMode === 1 ? e.deltaY * 40 : e.deltaY;
			if (Math.abs(accumulated) < 40) return;
			const dir = accumulated > 0 ? -1 : 1;
			accumulated = 0;
			const ui = useUi.getState();
			const before = ui.zoom;
			ui.setZoom(before + dir * ZOOM_STEP);
			const after = useUi.getState().zoom;
			if (after === before) return;
			const r = viewport.getBoundingClientRect();
			const y = e.clientY - r.top;
			const x = e.clientX - r.left;
			const top = viewport.scrollTop;
			const left = viewport.scrollLeft;
			requestAnimationFrame(() => {
				const k = after / before;
				viewport.scrollTop = (top + y) * k - y;
				viewport.scrollLeft = (left + x) * k - x;
			});
		};
		viewport.addEventListener("wheel", onWheel, { passive: false });
		return () => viewport.removeEventListener("wheel", onWheel);
	}, [viewport]);
}

/** Si ya se ajustó el zoom al ancho en móvil (una vez por sesión). */
let lastFittedZoom: number | null = null;

/** Píxeles CSS por milímetro a zoom 100 %. */
const PX_PER_MM = 96 / 25.4;

/** El ancho de miniatura más pequeño que cubre lo que se pinta (con el tope elegido). */
function widthFor(cardMm: number, scale: number, cap: ThumbnailWidth): ThumbnailWidth {
	const needed = cardMm * scale * (window.devicePixelRatio || 1);
	const fitting = WIDTHS.find((a) => a >= needed) ?? WIDTHS[WIDTHS.length - 1];
	return Math.min(fitting, cap) as ThumbnailWidth;
}

/**
 * **Panel central**: las hojas como saldrán impresas (las caras frontales;
 * «Ver reversos» enseña en cada casilla el dorso que llevará).
 */
export function PreviewPane() {
	const { t, mensaje: message } = useLang();
	const deck = useDeck((s) => s.deck);
	const canUndo = useDeck((s) => s.pasado.length > 0);
	const canRedo = useDeck((s) => s.futuro.length > 0);
	const plan = usePlan((s) => s.plan);
	const planError = usePlan((s) => s.error);
	const zoom = useUi((s) => s.zoom);
	const setZoom = useUi((s) => s.setZoom);
	const cardInfo = useUi((s) => s.infoCarta);
	const showBacks = useUi((s) => s.verReversos);
	const quality = useUi((s) => s.calidadVista);
	const [viewport, setViewport] = useState<HTMLDivElement | null>(null);
	const [deletion, setDeletion] = useState<Page | null>(null);
	const [dragging, setDragging] = useState<string[] | null>(null);
	const { tamano: sizeClass, tactil: isTouch } = useFormFactor();
	const mobile = sizeClass === "movil";
	const [options, setOptions] = useState(false);
	// Soltar ficheros sobre la vista: el propio hook no se registra en el móvil.
	useFileDrop();
	useKeyboardShortcuts();
	useWheelZoom(viewport);
	useTouchZoom(viewport, isTouch);

	// En móvil el zoom ajusta la hoja al ancho de la pantalla (a 80 % se sale
	// por la derecha) la primera vez y cada vez que cambia ese ancho (girar el
	// teléfono: el zoom de horizontal, de pie, dejaba la hoja cortada). Solo si
	// la persona no ha tocado el zoom desde el último ajuste: lo del pellizco
	// manda. La pestaña Hojas se desmonta al cambiar a Lista o Exportar y
	// volver no debe pisarlo, de ahí que el último ajuste viva fuera.
	const sheetWidth = plan?.pages[0]?.widthMm;
	useEffect(() => {
		if (!mobile || !viewport || !sheetWidth) return;
		const adjust = () => {
			// 32 de relleno de la columna y unos px de borde y de redondeo del zoom:
			// con solo 32 sobraban 4 px y salía una barra de desplazamiento.
			const freeWidth = viewport.clientWidth - 40;
			if (freeWidth <= 0) return;
			const z = Math.min(1, freeWidth / (sheetWidth * PX_PER_MM));
			const current = useUi.getState().zoom;
			if (lastFittedZoom === null || Math.abs(current - lastFittedZoom) < 0.02) {
				lastFittedZoom = z;
				setZoom(z);
			}
		};
		adjust();
		const ro = new ResizeObserver(adjust);
		ro.observe(viewport);
		return () => ro.disconnect();
	}, [mobile, viewport, sheetWidth, setZoom]);

	const scale = zoom * PX_PER_MM;
	const settings = deck?.settings;
	const cards = useMemo(() => new Map((deck?.cards ?? []).map((c) => [c.id, c])), [deck?.cards]);
	const fronts = useMemo(() => (plan?.pages ?? []).filter((p) => p.side === "front"), [plan]);
	const width = settings ? widthFor(settings.cardSize.widthMm, scale, quality) : quality;
	const perPage = plan ? plan.grid.cols * plan.grid.rows : 9;

	// Las casillas vacías de la última hoja.
	const emptySlots = useMemo<RectMm[]>(() => {
		const last = fronts.at(-1);
		if (!plan || !last) return [];
		const occupied = new Set(last.slots.map((s) => s.index));
		return (last.big ? plan.bigCells : plan.cells).filter((_, i) => !occupied.has(i));
	}, [plan, fronts]);

	// Con ratón, arrastrar la casilla entera a partir de 6 px. Con el dedo eso
	// pelearía con el scroll: se arrastra por el asa de la casilla seleccionada
	// (`slot-view.tsx`), con una espera corta que no se confunde con deslizar.
	const pointer = useSensor(PointerSensor, { activationConstraint: { distance: 6 } });
	const mouse = useSensor(MouseSensor, { activationConstraint: { distance: 6 } });
	const touch = useSensor(TouchSensor, { activationConstraint: { delay: 150, tolerance: 5 } });
	const sensors = useSensors(
		isTouch ? undefined : pointer,
		isTouch ? mouse : undefined,
		isTouch ? touch : undefined,
	);
	const onStart = useCallback((e: DragStartEvent) => {
		setDragging(targetIds(String(e.active.id)));
	}, []);
	const onRelease = useCallback(
		(e: DragEndEvent) => {
			const ids = dragging ?? [String(e.active.id)];
			setDragging(null);
			if (!e.over) return;
			const destination = String(e.over.id);
			dropOnto(ids, destination.startsWith("vacia:") ? null : destination);
		},
		[dragging],
	);

	const onDelete = useCallback((p: Page) => setDeletion(p), []);

	if (!deck || !settings) return <section className="h-full" />;

	const controls = (
		<>
			<WithTooltip content={t("Junta las copias, quita los huecos y deja las fijadas en su sitio")}>
				<Button
					size="xs"
					variant="outline"
					disabled={deck.cards.length < 2}
					onClick={() => autoArrange(t).catch((e) => toast.error(message(e)))}
				>
					<Icon icon="lucide:wand-2" />
					{t("Auto ordenar")}
				</Button>
			</WithTooltip>
			<Toggle
				size="sm"
				variant="outline"
				className="h-6 gap-1 px-2 text-xs [[data-tactil]_&]:h-11"
				pressed={cardInfo}
				onPressedChange={(v) => useUi.getState().setInfoCarta(v)}
			>
				<Icon icon="lucide:info" className="size-3" />
				{t("Info de carta")}
			</Toggle>
			<Toggle
				size="sm"
				variant="outline"
				className="h-6 gap-1 px-2 text-xs [[data-tactil]_&]:h-11"
				pressed={showBacks}
				onPressedChange={(v) => useUi.getState().setVerReversos(v)}
			>
				<Icon icon="lucide:square-stack" className="size-3" />
				{t("Ver reversos")}
			</Toggle>
			<ToggleGroup
				type="single"
				variant="outline"
				size="sm"
				value={settings.dfcFilter}
				onValueChange={(v) =>
					(v === "all" || v === "hideDfc") &&
					useDeck.getState().setAjustes((s) => ({ ...s, dfcFilter: v }))
				}
			>
				<ToggleGroupItem value="all" className="h-6 px-2 text-xs [[data-tactil]_&]:h-11">
					{t("Todas")}
				</ToggleGroupItem>
				<WithTooltip content={t("Quita las cartas de doble cara de las hojas y del PDF")}>
					<ToggleGroupItem value="hideDfc" className="h-6 px-2 text-xs [[data-tactil]_&]:h-11">
						{t("Ocultar DFC")}
					</ToggleGroupItem>
				</WithTooltip>
			</ToggleGroup>
			<WithTooltip
				content={t("Curva, maná, funciones, probabilidades de robo, precios y legalidad")}
			>
				<Button
					size="xs"
					variant="outline"
					disabled={deck.cards.length === 0}
					onClick={() => useUi.getState().abrir({ tipo: "estadisticas" })}
				>
					<Icon icon="lucide:bar-chart-3" />
					{t("Estadísticas")}
				</Button>
			</WithTooltip>
		</>
	);

	const zoomControls = (
		<>
			<WithTooltip content={t("Alejar")}>
				<Button
					size="icon-xs"
					variant="ghost"
					onClick={() => setZoom(zoom - ZOOM_STEP)}
					disabled={zoom <= ZOOM_MIN}
					aria-label={t("Alejar")}
				>
					<Icon icon="lucide:minus" />
				</Button>
			</WithTooltip>
			<WithTooltip content={t("Ctrl + rueda del ratón para acercar o alejar")}>
				<div>
					<NumberField
						valor={Math.round(zoom * 100)}
						onChange={(v) => setZoom((v ?? 100) / 100)}
						min={ZOOM_MIN * 100}
						max={ZOOM_MAX * 100}
						paso={5}
						sufijo="%"
						ancho="w-[4.5rem]"
						ariaLabel={t("Zoom de la vista previa")}
					/>
				</div>
			</WithTooltip>
			<WithTooltip content={t("Acercar")}>
				<Button
					size="icon-xs"
					variant="ghost"
					onClick={() => setZoom(zoom + ZOOM_STEP)}
					disabled={zoom >= ZOOM_MAX}
					aria-label={t("Acercar")}
				>
					<Icon icon="lucide:plus" />
				</Button>
			</WithTooltip>
			<WithTooltip content={t("Volver al 100 %")}>
				<Button
					size="icon-xs"
					variant="ghost"
					onClick={() => setZoom(1)}
					disabled={zoom === 1}
					aria-label={t("Volver al 100 %")}
				>
					<Icon icon="lucide:rotate-ccw" />
				</Button>
			</WithTooltip>
		</>
	);

	const notices = plan?.warnings ?? [];
	const paper = settings.landscape
		? t("{papel} apaisado", { papel: settings.paper })
		: settings.paper;

	return (
		<section className="flex h-full min-h-0 flex-col bg-muted/30 [&_[data-slot=button]]:text-xs [&_button[data-slot=tooltip-trigger]]:text-xs">
			<div
				className={cn(
					"flex items-center gap-1.5 border-b bg-background",
					// Móvil: la barra de arriba de siempre (`BarraSuperior`), en una fila.
					mobile ? "h-12 shrink-0 px-2" : "flex-wrap px-2.5 py-1.5",
				)}
				data-tutorial="vista-barra"
			>
				<WithTooltip content={t("La vista es aproximada; el resultado exacto es el del PDF.")}>
					<span className="mr-1 flex items-center gap-1.5 text-xs font-medium max-[639px]:hidden">
						<Icon icon="lucide:eye" className="size-3.5 text-muted-foreground" />
						{t("Vista {papel}", { papel: paper })}
					</span>
				</WithTooltip>
				<WithTooltip content={t("Deshacer (Ctrl+Z)")}>
					<Button
						size={mobile ? "icon-sm" : "icon-xs"}
						variant={mobile ? "ghost" : "outline"}
						disabled={!canUndo}
						aria-label={t("Deshacer")}
						onClick={() => useDeck.getState().deshacer()}
					>
						<Icon icon="lucide:undo-2" />
					</Button>
				</WithTooltip>
				<WithTooltip content={t("Rehacer (Ctrl+Mayús+Z)")}>
					<Button
						size={mobile ? "icon-sm" : "icon-xs"}
						variant={mobile ? "ghost" : "outline"}
						disabled={!canRedo}
						aria-label={t("Rehacer")}
						onClick={() => useDeck.getState().rehacer()}
					>
						<Icon icon="lucide:redo-2" />
					</Button>
				</WithTooltip>
				{mobile ? (
					<Button
						size="icon-sm"
						variant="ghost"
						onClick={() => setOptions(true)}
						aria-label={t("Opciones de la vista")}
					>
						<Icon icon="lucide:sliders-horizontal" />
					</Button>
				) : (
					controls
				)}
				{mobile ? (
					<div className="ml-auto flex items-center gap-1">
						<Button size="sm" onClick={() => useUi.getState().abrir({ tipo: "anadir" })}>
							<Icon icon="lucide:plus" />
							{t("Añadir carta")}
						</Button>
					</div>
				) : (
					<div className="ml-auto flex items-center gap-1">
						{zoomControls}
						<Button size="xs" onClick={() => useUi.getState().abrir({ tipo: "anadir" })}>
							<Icon icon="lucide:plus" />
							{t("Añadir carta")}
						</Button>
					</div>
				)}
			</div>

			{(notices.length > 0 || planError !== null) && (
				<div className="flex flex-col gap-1 border-b bg-amber-500/10 px-2.5 py-1.5 text-[11px] text-amber-700 dark:text-amber-300">
					{planError !== null && (
						<span className="flex items-center gap-1.5">
							<Icon icon="lucide:alert-triangle" className="size-3.5" />
							{message(planError)}
						</span>
					)}
					{notices.map((w) => (
						<span key={w.kind} className="flex items-center gap-1.5">
							<Icon icon="lucide:alert-triangle" className="size-3.5" />
							{w.kind === "dfcWithoutBack"
								? t(
										"{n} cartas de doble cara sin dúplex: su otra cara no se imprime (activa «Pares DFC intercalados» o el dúplex).",
										{ n: w.count },
									)
								: w.kind === "bigCardsDoNotFit"
									? t("{n} cartas grandes no caben en este papel y no se imprimen.", { n: w.count })
									: t("{n} cartas sin reverso: el deck no tiene reverso por defecto.", {
											n: w.count,
										})}
						</span>
					))}
				</div>
			)}

			<div className="relative min-h-0 flex-1" data-tutorial="vista-hojas">
				<ScrollArea className="h-full" onViewportChange={setViewport}>
					<ScrollRootContext.Provider value={viewport}>
						<DndContext
							sensors={sensors}
							onDragStart={onStart}
							onDragEnd={onRelease}
							onDragCancel={() => setDragging(null)}
						>
							{fronts.length === 0 ? (
								<Empty className="mt-16">
									<EmptyHeader>
										<EmptyMedia variant="icon">
											<Icon icon="lucide:layers" />
										</EmptyMedia>
										<EmptyTitle>{t("El deck está vacío")}</EmptyTitle>
										<EmptyDescription>
											{mobile
												? t(
														"Pega una lista en la pestaña «Lista» y pulsa «Cargar lista», o añade cartas una a una.",
													)
												: t(
														"Pega una lista a la izquierda y pulsa «Cargar lista», o añade cartas una a una.",
													)}
										</EmptyDescription>
									</EmptyHeader>
									<Button size="sm" onClick={() => useUi.getState().abrir({ tipo: "anadir" })}>
										<Icon icon="lucide:plus" />
										{t("Añadir carta")}
									</Button>
								</Empty>
							) : (
								<div className="flex w-max min-w-full flex-col items-center gap-6 px-4 py-5 pb-20">
									{fronts.map((p, i) => (
										<PageView
											key={p.index}
											pagina={p}
											numero={i + 1}
											total={fronts.length}
											escala={scale}
											cartas={cards}
											ajustes={settings}
											dorsoDeck={deck.defaultBack}
											ancho={width}
											celdas={i === fronts.length - 1 ? emptySlots : []}
											huecosLibres={showBacks === false}
											tactil={isTouch}
											onBorrar={onDelete}
										/>
									))}
								</div>
							)}
							<DragOverlay dropAnimation={null}>
								{dragging && (
									<DragPreview
										carta={cards.get(dragging[0])}
										total={dragging.length}
										ajustes={settings}
										ancho={width}
									/>
								)}
							</DragOverlay>
						</DndContext>
					</ScrollRootContext.Provider>
				</ScrollArea>
				<Button
					size="sm"
					variant="secondary"
					className="absolute right-4 bottom-4 shadow-lg"
					onClick={() => addPage(perPage)}
				>
					<Icon icon="lucide:file-plus-2" />
					{t("Añadir página")}
				</Button>
			</div>

			{/* Móvil: lo de la barra que no cabe (auto ordenar, reversos, DFC, estadísticas). */}
			{mobile && (
				<MenuSheet
					abierta={options}
					onCerrar={() => setOptions(false)}
					titulo={t("Opciones de la vista")}
				>
					<div className="flex flex-col gap-1.5">
						<span className="text-[10px] font-semibold tracking-widest text-muted-foreground uppercase">
							{t("Zoom")}
						</span>
						<div className="flex items-center gap-1">{zoomControls}</div>
					</div>
					<div className="flex flex-wrap items-center gap-2">{controls}</div>
				</MenuSheet>
			)}

			<ConfirmDialog
				abierto={deletion !== null}
				onCerrar={() => setDeletion(null)}
				titulo={t("¿Eliminar las cartas de esta página?")}
				descripcion={t("Se puede deshacer con Ctrl+Z.")}
				accion={t("Eliminar")}
				destructiva
				onConfirmar={() => {
					if (!deletion) return;
					removeCards([...new Set(deletion.slots.map((s) => s.cardId))]);
				}}
			/>
		</section>
	);
}

/** Supr borra la selección, Ctrl+D la duplica, Ctrl+A selecciona todo y Esc la quita. */
function useKeyboardShortcuts() {
	useEffect(() => {
		const onKeyDown = (e: KeyboardEvent) => {
			// El «atrás» de Android manda un Escape al `document` (`lib/atras.ts`): no es un elemento.
			const el = e.target instanceof Element ? e.target : null;
			if (
				el?.closest(
					"input, textarea, select, [contenteditable='true'], [role='dialog'], [role='menu']",
				)
			)
				return;
			const ui = useUi.getState();
			const mod = e.ctrlKey || e.metaKey;
			if (e.key === "Delete" && ui.seleccion.length) {
				e.preventDefault();
				removeCards(ui.seleccion);
			} else if (mod && e.key.toLowerCase() === "d" && ui.seleccion.length) {
				e.preventDefault();
				duplicateCards(ui.seleccion);
			} else if (mod && e.key.toLowerCase() === "a") {
				e.preventDefault();
				ui.seleccionar(useDeck.getState().deck?.cards.map((c) => c.id) ?? [], null);
			} else if (e.key === "Escape" && ui.seleccion.length) {
				ui.seleccionar([], null);
			}
		};
		window.addEventListener("keydown", onKeyDown);
		return () => window.removeEventListener("keydown", onKeyDown);
	}, []);
}

/**
 * Lo que va pegado al ratón al arrastrar: la propia carta, del tamaño de su
 * casilla (dnd-kit le da el de la que se arrastra) y algo inclinada; con
 * varias, una pila con el número.
 */
function DragPreview({
	carta: card,
	total,
	ajustes: settings,
	ancho: width,
}: {
	carta: DeckCard | undefined;
	total: number;
	ajustes: PrintSettings;
	ancho: ThumbnailWidth;
}) {
	const { t } = useLang();
	const url = card?.front
		? thumbnailUrl(card.front.blob, encodeParams(settings, card.edits, false, 0), width)
		: null;
	return (
		<div className="relative size-full rotate-2 cursor-grabbing">
			{total > 1 && (
				<div className="absolute inset-0 translate-x-1.5 translate-y-1.5 rotate-3 rounded-carta bg-muted shadow-lg ring-1 ring-black/20" />
			)}
			<div className="relative size-full overflow-hidden rounded-carta bg-muted opacity-95 shadow-2xl ring-2 ring-primary">
				{url ? (
					<img src={url} alt="" draggable={false} className="size-full object-cover" />
				) : (
					<div className="flex size-full items-center justify-center text-[10px] font-semibold tracking-wider text-muted-foreground uppercase">
						{card?.meta.name || t("Hueco")}
					</div>
				)}
			</div>
			{total > 1 && (
				<span className="absolute -top-2 -right-2 rounded-full bg-primary px-2 py-0.5 text-xs font-semibold text-primary-foreground shadow">
					{total}
				</span>
			)}
		</div>
	);
}
