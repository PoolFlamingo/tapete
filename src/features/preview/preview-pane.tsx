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

/** How much the zoom goes up or down with each step (buttons and wheel): 5 %. */
const ZOOM_STEP = 0.05;

/**
 * Ctrl (or Cmd) + wheel over the preview: zooms in or out in steps of 5 and keeps what is under the
 * mouse still. The listener is not passive so that it can cancel the browser's own zoom.
 */
function useWheelZoom(viewport: HTMLDivElement | null) {
	useEffect(() => {
		if (!viewport) return;
		let accumulated = 0;
		const onWheel = (e: WheelEvent) => {
			if (!(e.ctrlKey || e.metaKey)) return;
			e.preventDefault();
			// Mouse: one wheel notch is one step. Touchpad: it accumulates.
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

/** Whether the zoom has already been fitted to the width on mobile (once per session). */
let lastFittedZoom: number | null = null;

/** CSS pixels per millimeter at 100 % zoom. */
const PX_PER_MM = 96 / 25.4;

/** The smallest thumbnail width that covers what is painted (with the chosen cap). */
function widthFor(cardMm: number, scale: number, cap: ThumbnailWidth): ThumbnailWidth {
	const needed = cardMm * scale * (window.devicePixelRatio || 1);
	const fitting = WIDTHS.find((a) => a >= needed) ?? WIDTHS[WIDTHS.length - 1];
	return Math.min(fitting, cap) as ThumbnailWidth;
}

/**
 * **Center panel**: the sheets as they will be printed (the front faces; “Show backs” shows in each
 * slot the back it will have).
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
	// Dropping files onto the preview: the hook itself does not register on mobile.
	useFileDrop();
	useKeyboardShortcuts();
	useWheelZoom(viewport);
	useTouchZoom(viewport, isTouch);

	// On mobile the zoom fits the sheet to the screen width (at 80 % it goes off to the right) the
	// first time and every time that width changes (rotating the phone: the landscape zoom, in
	// portrait, left the sheet cut off). Only if the person has not touched the zoom since the last
	// fit: the pinch rules. The Sheets tab is unmounted on switching to List or Export, and coming
	// back must not override it, hence the last fit lives outside.
	const sheetWidth = plan?.pages[0]?.widthMm;
	useEffect(() => {
		if (!mobile || !viewport || !sheetWidth) return;
		const adjust = () => {
			// 32 of column padding and a few px for the border and the zoom rounding: with just 32 there
			// were 4 px too many and a scrollbar appeared.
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

	// The empty slots of the last sheet.
	const emptySlots = useMemo<RectMm[]>(() => {
		const last = fronts.at(-1);
		if (!plan || !last) return [];
		const occupied = new Set(last.slots.map((s) => s.index));
		return (last.big ? plan.bigCells : plan.cells).filter((_, i) => !occupied.has(i));
	}, [plan, fronts]);

	// With a mouse, drag the whole slot from 6 px on. With a finger that would fight with scrolling:
	// it is dragged by the handle of the selected slot (`slot-view.tsx`), with a short delay that is
	// not mistaken for swiping.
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
			<WithTooltip
				content={t("Groups copies, removes empty slots and leaves locked cards in place")}
			>
				<Button
					size="xs"
					variant="outline"
					disabled={deck.cards.length < 2}
					onClick={() => autoArrange(t).catch((e) => toast.error(message(e)))}
				>
					<Icon icon="lucide:wand-2" />
					{t("Auto arrange")}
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
				{t("Card info")}
			</Toggle>
			<Toggle
				size="sm"
				variant="outline"
				className="h-6 gap-1 px-2 text-xs [[data-tactil]_&]:h-11"
				pressed={showBacks}
				onPressedChange={(v) => useUi.getState().setVerReversos(v)}
			>
				<Icon icon="lucide:square-stack" className="size-3" />
				{t("Show backs")}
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
					{t("All")}
				</ToggleGroupItem>
				<WithTooltip content={t("Removes double-faced cards from the sheets and the PDF")}>
					<ToggleGroupItem value="hideDfc" className="h-6 px-2 text-xs [[data-tactil]_&]:h-11">
						{t("Hide DFC")}
					</ToggleGroupItem>
				</WithTooltip>
			</ToggleGroup>
			<WithTooltip content={t("Curve, mana, roles, draw odds, prices and legality")}>
				<Button
					size="xs"
					variant="outline"
					disabled={deck.cards.length === 0}
					onClick={() => useUi.getState().abrir({ tipo: "estadisticas" })}
				>
					<Icon icon="lucide:bar-chart-3" />
					{t("Stats")}
				</Button>
			</WithTooltip>
		</>
	);

	const zoomControls = (
		<>
			<WithTooltip content={t("Zoom out")}>
				<Button
					size="icon-xs"
					variant="ghost"
					onClick={() => setZoom(zoom - ZOOM_STEP)}
					disabled={zoom <= ZOOM_MIN}
					aria-label={t("Zoom out")}
				>
					<Icon icon="lucide:minus" />
				</Button>
			</WithTooltip>
			<WithTooltip content={t("Ctrl + mouse wheel to zoom in or out")}>
				<div>
					<NumberField
						valor={Math.round(zoom * 100)}
						onChange={(v) => setZoom((v ?? 100) / 100)}
						min={ZOOM_MIN * 100}
						max={ZOOM_MAX * 100}
						paso={5}
						sufijo="%"
						ancho="w-[4.5rem]"
						ariaLabel={t("Preview zoom")}
					/>
				</div>
			</WithTooltip>
			<WithTooltip content={t("Zoom in")}>
				<Button
					size="icon-xs"
					variant="ghost"
					onClick={() => setZoom(zoom + ZOOM_STEP)}
					disabled={zoom >= ZOOM_MAX}
					aria-label={t("Zoom in")}
				>
					<Icon icon="lucide:plus" />
				</Button>
			</WithTooltip>
			<WithTooltip content={t("Back to 100%")}>
				<Button
					size="icon-xs"
					variant="ghost"
					onClick={() => setZoom(1)}
					disabled={zoom === 1}
					aria-label={t("Back to 100%")}
				>
					<Icon icon="lucide:rotate-ccw" />
				</Button>
			</WithTooltip>
		</>
	);

	const notices = plan?.warnings ?? [];
	const paper = settings.landscape
		? t("{papel} landscape", { papel: settings.paper })
		: settings.paper;

	return (
		<section className="flex h-full min-h-0 flex-col bg-muted/30 [&_[data-slot=button]]:text-xs [&_button[data-slot=tooltip-trigger]]:text-xs">
			<div
				className={cn(
					"flex items-center gap-1.5 border-b bg-background",
					// Mobile: the usual top bar (`TopBar`), in one row.
					mobile ? "h-12 shrink-0 px-2" : "flex-wrap px-2.5 py-1.5",
				)}
				data-tutorial="vista-barra"
			>
				<WithTooltip content={t("The preview is approximate; the PDF is the exact result.")}>
					<span className="mr-1 flex items-center gap-1.5 text-xs font-medium max-[639px]:hidden">
						<Icon icon="lucide:eye" className="size-3.5 text-muted-foreground" />
						{t("{papel} preview", { papel: paper })}
					</span>
				</WithTooltip>
				<WithTooltip content={t("Undo (Ctrl+Z)")}>
					<Button
						size={mobile ? "icon-sm" : "icon-xs"}
						variant={mobile ? "ghost" : "outline"}
						disabled={!canUndo}
						aria-label={t("Undo")}
						onClick={() => useDeck.getState().deshacer()}
					>
						<Icon icon="lucide:undo-2" />
					</Button>
				</WithTooltip>
				<WithTooltip content={t("Redo (Ctrl+Shift+Z)")}>
					<Button
						size={mobile ? "icon-sm" : "icon-xs"}
						variant={mobile ? "ghost" : "outline"}
						disabled={!canRedo}
						aria-label={t("Redo")}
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
						aria-label={t("View options")}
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
							{t("Add card")}
						</Button>
					</div>
				) : (
					<div className="ml-auto flex items-center gap-1">
						{zoomControls}
						<Button size="xs" onClick={() => useUi.getState().abrir({ tipo: "anadir" })}>
							<Icon icon="lucide:plus" />
							{t("Add card")}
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
										"{n} double-faced cards without duplex: their other face isn't printed (turn on “Interleaved DFC pairs” or duplex).",
										{ n: w.count },
									)
								: w.kind === "bigCardsDoNotFit"
									? t("{n} large cards don't fit on this paper and won't be printed.", {
											n: w.count,
										})
									: t("{n} cards without a back: the deck has no default back.", {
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
										<EmptyTitle>{t("The deck is empty")}</EmptyTitle>
										<EmptyDescription>
											{mobile
												? t(
														"Paste a list in the “List” tab and tap “Load list”, or add cards one by one.",
													)
												: t(
														"Paste a list on the left and click “Load list”, or add cards one by one.",
													)}
										</EmptyDescription>
									</EmptyHeader>
									<Button size="sm" onClick={() => useUi.getState().abrir({ tipo: "anadir" })}>
										<Icon icon="lucide:plus" />
										{t("Add card")}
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
					{t("Add page")}
				</Button>
			</div>

			{/* Mobile: what does not fit in the bar (auto sort, backs, DFC, statistics). */}
			{mobile && (
				<MenuSheet abierta={options} onCerrar={() => setOptions(false)} titulo={t("View options")}>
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
				titulo={t("Delete the cards on this page?")}
				descripcion={t("You can undo with Ctrl+Z.")}
				accion={t("Delete")}
				destructiva
				onConfirmar={() => {
					if (!deletion) return;
					removeCards([...new Set(deletion.slots.map((s) => s.cardId))]);
				}}
			/>
		</section>
	);
}

/** Del deletes the selection, Ctrl+D duplicates it, Ctrl+A selects everything and Esc clears it. */
function useKeyboardShortcuts() {
	useEffect(() => {
		const onKeyDown = (e: KeyboardEvent) => {
			// Android's “back” sends an Escape to the `document` (`lib/back.ts`): it is not an element.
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
 * What sticks to the mouse while dragging: the card itself, the size of its slot (dnd-kit gives it
 * that of the dragged one) and slightly tilted; with several, a stack with the number.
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
						{card?.meta.name || t("Empty slot")}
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
