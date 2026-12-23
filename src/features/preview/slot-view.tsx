import { useDraggable, useDroppable } from "@dnd-kit/core";
import { memo, useCallback } from "react";
import type { DeckCard } from "@/bindings/DeckCard";
import type { FaceImage } from "@/bindings/FaceImage";
import type { PrintSettings } from "@/bindings/PrintSettings";
import type { Slot } from "@/bindings/Slot";
import { Icon } from "@/components/icon";
import { useLang } from "@/components/language-provider";
import { WithTooltip } from "@/components/ui/with-tooltip";
import { ownDataOf } from "@/features/design/groups";
import { cardBadges } from "@/lib/cards";
import { encodeParams, type ThumbnailWidth, thumbnailUrl } from "@/lib/image-url";
import { cn } from "@/lib/utils";
import { useUi } from "@/stores/ui-store";
import { addAtBlank, selectWithClick } from "./card-actions";
import { SlotMenu } from "./slot-menu";
import { openContextMenu, tapOpensMenu } from "./touch-menu";

const TONES = {
	info: "bg-sky-600/90 text-white",
	notice: "bg-amber-500/90 text-black",
	error: "bg-red-600/90 text-white",
	mark: "bg-violet-600/90 text-white",
} as const;

/**
 * An occupied slot of the preview. It is placed at the plan's `trim` and inside it crops the image
 * to the bleed rectangle (`slot.bleed`), just as the PDF does: the image carries the full bleed on
 * all four sides and the box keeps what the paper really gets.
 */
export const SlotView = memo(function SlotView({
	slot,
	card,
	scale,
	settings,
	deckBack,
	withImage,
	width,
	touch: isTouch,
}: {
	slot: Slot;
	card: DeckCard | undefined;
	scale: number;
	settings: PrintSettings;
	deckBack: FaceImage | null;
	withImage: boolean;
	width: ThumbnailWidth;
	/** Being touched with a finger: the handle drags and a tap on the selected one opens the menu. */
	touch: boolean;
}) {
	const { t } = useLang();
	const id = slot.cardId;
	const selected = useUi(useCallback((s) => s.selection.includes(id), [id]));
	const showBacks = useUi((s) => s.showBacks);
	const info = useUi((s) => s.cardInfo);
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

	// Which image is shown: the slot's or, with “Show backs”, the back the card will have (in its
	// place and unmirrored; preview only).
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
				// To the slot's size (big cards have their own).
				{
					...encodeParams(settings, edits, isBack, full),
					card: { widthMm: trim.w, heightMm: trim.h },
					// The Tapete seal, as it will print (Rust decides the language: `Slot.seal`) and
					// with the look chosen in the export panel.
					seal: slot.seal,
					sealStyle: settings.seal,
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
				data-card={id}
				// With a mouse, the whole slot drags. With a finger, only the handle: swiping over the slot
				// is scrolling, and long-pressing it opens the menu.
				{...(isTouch ? {} : drag.listeners)}
				{...drag.attributes}
				role="button"
				aria-label={card?.meta.name || t("Empty slot")}
				aria-pressed={selected}
				onClick={(ev) => {
					const wasSelected = useUi.getState().selection.includes(id);
					selectWithClick(id, ev);
					const modifier = ev.ctrlKey || ev.metaKey || ev.shiftKey;
					// A single click on an empty slot opens “Add card” to fill it.
					if (hole && !modifier) addAtBlank(id);
					// With a finger, a tap on the already selected one opens its menu (long-pressing it opens
					// it too, through Radix's `ContextMenu`).
					if (
						tapOpensMenu({
							touch: isTouch,
							wasSelected: wasSelected,
							slot: hole,
							modifier: modifier,
							toques: ev.detail,
						})
					) {
						openContextMenu(ev.currentTarget, ev.clientX, ev.clientY);
					}
				}}
				onDoubleClick={() => card?.front && useUi.getState().open({ kind: "edit", id })}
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

				{/* On top, in the trim frame: selection, marks and info. */}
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
					// On an experimental card, under the title: its name is what tells which one it is.
					<div
						className={cn(
							"absolute top-1 left-1 flex flex-wrap gap-0.5",
							card && ownDataOf(card) && "top-[11.5%]",
						)}
					>
						{badges.map((m) => (
							<WithTooltip key={m.text} content={t(m.help)}>
								<span
									className={cn(
										"rounded-[3px] px-1 py-px font-mono text-[8px] leading-tight font-bold shadow-sm",
										TONES[m.tone],
									)}
								>
									{t(m.text)}
								</span>
							</WithTooltip>
						))}
					</div>
				)}
				{/* With a finger, the drag handle: only on the selected slot. */}
				{isTouch && selected && !hole && (
					<button
						type="button"
						ref={drag.setActivatorNodeRef}
						{...drag.listeners}
						aria-label={t("Drag to move")}
						// The handle is not a tap on the slot (it neither selects it nor opens its menu).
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
