import { useDraggable, useDroppable } from "@dnd-kit/core";
import { memo, useCallback } from "react";
import type { DeckCard } from "@/bindings/DeckCard";
import type { FaceImage } from "@/bindings/FaceImage";
import type { PrintSettings } from "@/bindings/PrintSettings";
import type { Slot } from "@/bindings/Slot";
import { Icon } from "@/components/icon";
import { useLang } from "@/components/language-provider";
import { WithTooltip } from "@/components/ui/with-tooltip";
import { cardBadges } from "@/lib/cards";
import { encodeParams, type ThumbnailWidth, thumbnailUrl } from "@/lib/image-url";
import { cn } from "@/lib/utils";
import { useUi } from "@/stores/ui-store";
import { addAtBlank, selectWithClick } from "./card-actions";
import { SlotMenu } from "./slot-menu";
import { openContextMenu, tapOpensMenu } from "./touch-menu";

const TONES = {
	info: "bg-sky-600/90 text-white",
	aviso: "bg-amber-500/90 text-black",
	error: "bg-red-600/90 text-white",
	marca: "bg-violet-600/90 text-white",
} as const;

/**
 * Una casilla ocupada de la vista previa. Se coloca en el `trim` del plan y
 * dentro recorta la imagen al rectángulo de sangrado (`slot.bleed`), igual
 * que hace el PDF: la imagen trae el sangrado completo en los cuatro lados y
 * la caja se queda con lo que el papel lleva de verdad.
 */
export const SlotView = memo(function SlotView({
	slot,
	carta: card,
	escala: scale,
	ajustes: settings,
	dorsoDeck: deckBack,
	conImagen: withImage,
	ancho: width,
	tactil: isTouch,
}: {
	slot: Slot;
	carta: DeckCard | undefined;
	escala: number;
	ajustes: PrintSettings;
	dorsoDeck: FaceImage | null;
	conImagen: boolean;
	ancho: ThumbnailWidth;
	/** Se toca con el dedo: arrastra el asa y un toque en la seleccionada abre el menú. */
	tactil: boolean;
}) {
	const { t } = useLang();
	const id = slot.cardId;
	const selected = useUi(useCallback((s) => s.seleccion.includes(id), [id]));
	const showBacks = useUi((s) => s.verReversos);
	const info = useUi((s) => s.infoCarta);
	const drag = useDraggable({ id });
	const drop = useDroppable({ id });
	const setRef = useCallback(
		(el: HTMLElement | null) => {
			drag.setNodeRef(el);
			drop.setNodeRef(el);
		},
		[drag.setNodeRef, drop.setNodeRef],
	);

	const { trim, bleed } = slot;
	const full = slot.bleedFullMm;
	const e = scale;

	// Qué imagen se enseña: la de la casilla o, con «Ver reversos», el dorso
	// que llevará la carta (en su sitio y sin espejo; solo vista).
	let image: FaceImage | null = slot.image;
	let isBack = slot.face === "back";
	let edits = slot.applyEdits ? (card?.edits ?? null) : null;
	if (showBacks && slot.face !== "back" && card) {
		image = card.back.kind === "dfc" || card.back.kind === "custom" ? card.back.image : deckBack;
		isBack = true;
		edits = null;
	}
	const url = image
		? thumbnailUrl(
				image.blob,
				// A la medida de la casilla (las cartas grandes llevan la suya).
				{
					...encodeParams(settings, edits, isBack, full),
					card: { widthMm: trim.w, heightMm: trim.h },
					// El sello de Tapete, como saldrá impreso (el idioma lo decide Rust: `Slot.sello`).
					sello: slot.sello,
				},
				width,
			)
		: null;
	const badges = card && !showBacks ? cardBadges(card) : [];
	const hole = card?.source.kind === "blank";

	return (
		<SlotMenu id={id}>
			<div
				ref={setRef}
				data-carta={id}
				// Con ratón, la casilla entera arrastra. Con el dedo, solo el asa: deslizar
				// por la casilla es hacer scroll y mantenerla pulsada abre el menú.
				{...(isTouch ? {} : drag.listeners)}
				{...drag.attributes}
				role="button"
				aria-label={card?.meta.name || t("Hueco")}
				aria-pressed={selected}
				onClick={(ev) => {
					const wasSelected = useUi.getState().seleccion.includes(id);
					selectWithClick(id, ev);
					const modifier = ev.ctrlKey || ev.metaKey || ev.shiftKey;
					// Un clic suelto en un hueco abre «Añadir carta» para llenarlo.
					if (hole && !modifier) addAtBlank(id);
					// Con el dedo, un toque en la ya seleccionada abre su menú (mantenerla
					// pulsada lo abre también, por el `ContextMenu` de Radix).
					if (
						tapOpensMenu({
							tactil: isTouch,
							estabaSeleccionada: wasSelected,
							hueco: hole,
							modificador: modifier,
							toques: ev.detail,
						})
					) {
						openContextMenu(ev.currentTarget, ev.clientX, ev.clientY);
					}
				}}
				onDoubleClick={() => card?.front && useUi.getState().abrir({ tipo: "editar", id })}
				className={cn(
					"group absolute cursor-grab outline-none active:cursor-grabbing",
					drag.isDragging && "opacity-40",
				)}
				style={{ left: trim.x * e, top: trim.y * e, width: trim.w * e, height: trim.h * e }}
			>
				<div
					className={cn(
						"absolute overflow-hidden",
						hole ? "rounded-sm border border-dashed border-muted-foreground/40" : "bg-muted",
					)}
					style={{
						left: (bleed.x - trim.x) * e,
						top: (bleed.y - trim.y) * e,
						width: bleed.w * e,
						height: bleed.h * e,
					}}
				>
					{url && withImage ? (
						<img
							src={url}
							alt=""
							draggable={false}
							decoding="async"
							loading="lazy"
							className="absolute max-w-none select-none"
							style={{
								left: (trim.x - full - bleed.x) * e,
								top: (trim.y - full - bleed.y) * e,
								width: (trim.w + 2 * full) * e,
								height: (trim.h + 2 * full) * e,
							}}
						/>
					) : hole ? (
						<div className="flex size-full items-center justify-center text-muted-foreground/60">
							<Icon icon="lucide:plus" className="size-5" />
						</div>
					) : !image ? (
						<div className="flex size-full flex-col items-center justify-center gap-1 p-2 text-center text-[10px] text-muted-foreground">
							<Icon icon="lucide:image-off" className="size-4" />
							{card?.meta.name}
						</div>
					) : null}
				</div>

				{/* Encima, en el marco del trim: selección, marcas e info. */}
				<div
					className={cn(
						"pointer-events-none absolute inset-0 rounded-[3px] transition-shadow",
						selected
							? "ring-2 ring-primary ring-offset-1 ring-offset-background"
							: "group-hover:ring-1 group-hover:ring-primary/50",
						drop.isOver && !drag.isDragging && "ring-2 ring-sky-500",
					)}
				/>
				{badges.length > 0 && (
					<div className="absolute top-1 left-1 flex flex-wrap gap-0.5">
						{badges.map((m) => (
							<WithTooltip key={m.texto} content={t(m.ayuda)}>
								<span
									className={cn(
										"rounded-[3px] px-1 py-px font-mono text-[8px] leading-tight font-bold shadow-sm",
										TONES[m.tono],
									)}
								>
									{t(m.texto)}
								</span>
							</WithTooltip>
						))}
					</div>
				)}
				{/* Con el dedo, el asa para arrastrar: solo en la casilla seleccionada. */}
				{isTouch && selected && !hole && (
					<button
						type="button"
						ref={drag.setActivatorNodeRef}
						{...drag.listeners}
						aria-label={t("Arrastrar para mover")}
						// El asa no es un toque en la casilla (no la selecciona ni abre su menú).
						onPointerDown={(ev) => ev.stopPropagation()}
						onClick={(ev) => ev.stopPropagation()}
						style={{ touchAction: "none" }}
						className="absolute bottom-1 left-1/2 flex size-11 -translate-x-1/2 items-center justify-center rounded-full bg-background/90 text-foreground shadow-md ring-1 ring-black/20"
					>
						<Icon icon="lucide:grip" className="size-5" />
					</button>
				)}
				{card?.locked && (
					<span className="absolute top-1 right-1 rounded-full bg-background/85 p-0.5 shadow-sm">
						<Icon icon="lucide:lock" className="size-2.5" />
					</span>
				)}
				{info && card && !hole && (
					<div className="absolute inset-x-0 bottom-0 truncate bg-black/70 px-1 py-0.5 text-[9px] leading-tight text-white">
						{card.meta.name}
						{card.meta.set && (
							<span className="opacity-70">
								{" "}
								· {card.meta.set.toUpperCase()} {card.meta.collectorNumber}
								{card.meta.lang && card.meta.lang !== "en" ? ` · ${card.meta.lang}` : ""}
							</span>
						)}
					</div>
				)}
			</div>
		</SlotMenu>
	);
});
