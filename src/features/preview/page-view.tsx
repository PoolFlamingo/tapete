import { useDroppable } from "@dnd-kit/core";
import { memo, useState } from "react";
import type { DeckCard } from "@/bindings/DeckCard";
import type { FaceImage } from "@/bindings/FaceImage";
import type { LineMm } from "@/bindings/LineMm";
import type { Page } from "@/bindings/Page";
import type { PrintSettings } from "@/bindings/PrintSettings";
import type { RectMm } from "@/bindings/RectMm";
import { Icon } from "@/components/icon";
import { useLang } from "@/components/language-provider";
import { Button } from "@/components/ui/button";
import { WithTooltip } from "@/components/ui/with-tooltip";
import type { ThumbnailWidth } from "@/lib/image-url";
import { cn } from "@/lib/utils";
import { useUi } from "@/stores/ui-store";
import { SlotView } from "./slot-view";
import { useVisible } from "./visibility";

/** Grosor de las guías en mm (1 px CSS = 0,2646 mm). */
const PX_TO_MM = 25.4 / 96;

/**
 * Una hoja de la vista previa, del tamaño del papel a la escala del zoom.
 * Las casillas siempre están (son destinos del arrastre); las imágenes solo
 * mientras la hoja está cerca de la vista.
 */
export const PageView = memo(function PageView({
	pagina: page,
	numero: cardNumber,
	total,
	escala: scale,
	cartas: cards,
	ajustes: settings,
	dorsoDeck: deckBack,
	ancho: width,
	celdas: cells,
	huecosLibres: freeSlots,
	tactil: isTouch,
	onBorrar: onDelete,
}: {
	pagina: Page;
	numero: number;
	total: number;
	escala: number;
	cartas: Map<string, DeckCard>;
	ajustes: PrintSettings;
	dorsoDeck: FaceImage | null;
	ancho: ThumbnailWidth;
	/** Casillas vacías de esta hoja (solo la última tiene). */
	celdas: RectMm[];
	huecosLibres: boolean;
	tactil: boolean;
	onBorrar: (page: Page) => void;
}) {
	const { t } = useLang();
	const [sheet, setSheet] = useState<HTMLDivElement | null>(null);
	const visible = useVisible(sheet);
	const e = scale;
	const guides = settings.cutGuides;

	return (
		<div className="flex flex-col items-center gap-1.5">
			<div
				className="flex items-center justify-between gap-2.5 text-[10px] font-semibold tracking-widest text-muted-foreground uppercase"
				style={{ width: page.widthMm * e }}
			>
				<span>{t("Página {n} de {total}", { n: cardNumber, total })}</span>
				<WithTooltip content={t("Eliminar las cartas de esta página")}>
					<Button
						size="icon-xs"
						variant="ghost"
						onClick={() => onDelete(page)}
						aria-label={t("Eliminar las cartas de esta página")}
					>
						<Icon icon="lucide:trash-2" />
					</Button>
				</WithTooltip>
			</div>
			<div
				ref={setSheet}
				className="relative bg-white shadow-md ring-1 ring-black/10"
				style={{ width: page.widthMm * e, height: page.heightMm * e }}
			>
				{page.slots.map((s) => (
					<SlotView
						key={`${s.cardId}:${s.face}`}
						slot={s}
						carta={cards.get(s.cardId)}
						escala={e}
						ajustes={settings}
						dorsoDeck={deckBack}
						conImagen={visible}
						ancho={width}
						tactil={isTouch}
					/>
				))}
				{cells.map((c, i) => (
					<EmptyCell key={`${c.x}:${c.y}`} celda={c} escala={e} primera={i === 0 && freeSlots} />
				))}
				{guides.enabled && page.guides.length > 0 && (
					<svg
						aria-hidden
						className="pointer-events-none absolute inset-0"
						width={page.widthMm * e}
						height={page.heightMm * e}
						viewBox={`0 0 ${page.widthMm} ${page.heightMm}`}
					>
						{page.guides.map((l: LineMm) => (
							<line
								key={`${l.x1}:${l.y1}:${l.x2}:${l.y2}`}
								x1={l.x1}
								y1={l.y1}
								x2={l.x2}
								y2={l.y2}
								stroke={guides.color}
								strokeWidth={guides.widthPx * PX_TO_MM}
							/>
						))}
					</svg>
				)}
			</div>
		</div>
	);
});

/** Una casilla sin carta; un clic abre «Añadir carta». La primera lo rotula. */
function EmptyCell({
	celda: cell,
	escala: scale,
	primera: first,
}: {
	celda: RectMm;
	escala: number;
	primera: boolean;
}) {
	const { t } = useLang();
	const drop = useDroppable({ id: `vacia:${cell.x}:${cell.y}` });
	const e = scale;
	return (
		<div
			ref={drop.setNodeRef}
			className={cn(
				"absolute rounded-sm border border-dashed border-black/15",
				drop.isOver && "border-sky-500 bg-sky-500/10",
			)}
			style={{ left: cell.x * e, top: cell.y * e, width: cell.w * e, height: cell.h * e }}
		>
			<button
				type="button"
				aria-label={t("Añadir carta")}
				onClick={() => useUi.getState().abrir({ tipo: "anadir" })}
				className="flex size-full flex-col items-center justify-center gap-1 text-[10px] font-semibold tracking-wider text-black/40 uppercase hover:bg-black/5 hover:text-black/70"
			>
				<Icon icon="lucide:plus" className="size-5" />
				{first && t("Añadir carta")}
			</button>
		</div>
	);
}
