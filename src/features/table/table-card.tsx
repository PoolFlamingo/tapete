import { memo, useRef } from "react";
import type { CardId } from "@/bindings/CardId";
import type { CardView } from "@/bindings/CardView";
import { Icon } from "@/components/icon";
import { useLang } from "@/components/language-provider";
import { useFormFactor } from "@/lib/form-factor";
import { cn } from "@/lib/utils";
import { isInFlight, originOf, useLive } from "@/stores/live-store";
import { useReplay } from "@/stores/replay-store";
import { useTable } from "@/stores/table-store";
import { useUi } from "@/stores/ui-store";
import { Badges } from "./badges";
import { CardImage, visibleFace } from "./card-image";
import { useCardPlane } from "./card-plane";
import { COLORS } from "./colors";
import { CARD_EDGE, handVars, PRESETS_3D } from "./depth";
import { hasHover, useEnlarge } from "./enlarge";
import { useFlip } from "./flip";
import { useNoAnimations } from "./fps";
import { LinkedMark } from "./linked/marks";
import { CardMenu, useOpenCardMenu } from "./menus/card-menu";
import { isRecentCard } from "./recent";
import { useScreen } from "./screen";
import { useWave } from "./wave";

export type PressHandler = (e: React.PointerEvent, c: CardView) => void;

/**
 * The 3D effect on the hand (Settings > Table > "3D effect"): the card leans back
 * a few degrees on its bottom edge, as if held over the table, with a far
 * perspective so that it does not deform (Pablo, 2026-12-06: just enough to read
 * as 3D). A thin light edge above and a dark one below give it thickness, and its
 * shadow falls on the playmat. Whole classes for Tailwind; the depth comes from
 * the preset's variables (`handVars` in `depth.ts`).
 */
export const HAND_3D = `relative origin-bottom ${CARD_EDGE} [transform:perspective(var(--hand-persp,1200px))_rotateX(var(--hand-tilt,6deg))] [box-shadow:0_1px_2px_rgba(0,0,0,0.5),0_var(--hand-drop,6px)_calc(var(--hand-shadow,1)*12px)_-2px_rgba(0,0,0,0.55)]`;
/** When pointed at, it straightens and rises off the playmat: it grows, and its shadow falls further and blurs. */
const HAND_3D_HOVER =
	"group-hover:[transform:perspective(var(--hand-persp,1200px))_rotateX(0deg)_translateY(-38%)_scale(1.12)] group-hover:[box-shadow:0_calc(var(--hand-drop,6px)*3.5)_calc(var(--hand-shadow,1)*30px)_-6px_rgba(0,0,0,0.6)]";

/**
 * The image width of a battlefield card measuring `w` px: the same for the card
 * and for its dragged copy (another width is another URL, another load and a
 * flicker on release).
 */
export function cardImageWidth(w: number, quality: 146 | 244 | 488): 146 | 244 | 488 {
	return quality === 488 || w > 200 ? 488 : w > 120 ? 244 : quality;
}

/**
 * **A card on the table**, in its place (`x`, `y`: the center in board pixels).
 * The image goes at the width Settings > Table says; tapped, face down (with the
 * back), with its badges and its menu. It repaints only if it changes (`memo`
 * and the selector of its id in the store).
 */
export const TableCardView = memo(function TableCardView({
	id,
	x,
	y,
	w,
	h,
	rotation: spin = 0,
	z,
	onPress,
	onDoubleClick,
	insignias: badges = true,
	lift = false,
	depth = false,
}: {
	id: CardId;
	x: number;
	y: number;
	w: number;
	h: number;
	/** Extra rotation (the hand fan), in degrees. */
	rotation?: number;
	z?: number;
	onPress: PressHandler;
	onDoubleClick?: (c: CardView) => void;
	insignias?: boolean;
	/** Lifts on hover (the hand). */
	lift?: boolean;
	/** With the 3D effect (the hand): perspective and shadow, and on lifting it rises towards the viewer. */
	depth?: boolean;
}) {
	const c = useTable((s) => s.cards[id]);
	const me = useTable((s) => s.me);
	const chosen = useTable((s) => s.selection.includes(id));
	// The only chosen one carries the menu's "⋯" button (with a finger there is no right click).
	const isOnlySelected = useTable((s) => s.selection.length === 1 && s.selection[0] === id);
	const { touch: isTouch } = useFormFactor();
	// With a finger, reading enlarged is a tap (handled by `board.tsx`); entering and leaving, mouse.
	const enlarge = useEnlarge(id, false);
	const pointerKind = useRef("mouse");
	const quality = useUi((s) => s.table.quality);
	const reduceMotion = useNoAnimations();
	const wave = useWave((s) => s.delays[id]);
	// One of the last cards someone else touched: it shines until their next action.
	const recent = useTable((s) => isRecentCard(s.log, id, s.me));
	// In a replay, how long sliding to the new point lasts (0: right now, without animation).
	const isReplay = useReplay((s) => s.isActive !== null);
	const replayAnimationMs = useReplay((s) => s.animateMs);
	const jumps = useReplay((s) => s.jumps);
	const shadows = useUi((s) => s.table.shadows);
	const preset3d = useUi((s) => PRESETS_3D[s.table.intensity3d] ?? PRESETS_3D.medium);
	// While carried in the hand. Once dropped, `othersInFlight` hides it until it arrives.
	const isDragging = useScreen(
		(s) => !s.dragging?.dropped && (s.dragging?.ids.includes(id) ?? false),
	);
	// It goes with a dragged one (attached or stacked): it is seen in the drag until
	// its card arrives, and then it is placed next to it without sliding.
	const accompanies = useScreen((s) => s.dragging?.others.includes(id) ?? false);
	// Just dropped (here or by someone else): it lands without sliding from where it was.
	const lands = useLive((s) => s.dropped[id] !== undefined) || accompanies;
	// Someone else is dragging it (or it was just dropped and its move has not arrived):
	// it is not painted in its previous place, the drag is seen and nothing else.
	const othersInFlight = useLive((s) =>
		isInFlight(s, id, () => {
			const c = useTable.getState().cards[id];
			return originOf(c ?? { zone: null, pos: null });
		}),
	);
	const resizing = useScreen((s) => s.resizing);
	const ref = useRef<HTMLDivElement>(null);
	useFlip(
		id,
		ref,
		!reduceMotion && !resizing && (!isReplay || replayAnimationMs > 0),
		`${c?.zone.type}${JSON.stringify(c?.zone)}${x}|${y}|${jumps}`,
		isReplay ? { duration: replayAnimationMs, noExpiry: true } : undefined,
	);
	const width = cardImageWidth(w, quality);
	// Turning over, landing, appearing… (`card-fx.ts`), in its own layer.
	const { plane, under, over, above } = useCardPlane(id, width, lands);
	if (!c) return null;
	const known = c.origin !== null && !c.faceDown;
	return (
		<CardMenu c={c}>
			<div
				ref={ref}
				data-card={id}
				data-tapped={c.tapped ? "" : undefined}
				onPointerDown={(e) => {
					pointerKind.current = e.pointerType;
					onPress(e, c);
				}}
				// The double tap is detected by `board.tsx`; the finger's `dblclick` is not reliable.
				onDoubleClick={() => hasHover(pointerKind.current) && onDoubleClick?.(c)}
				{...enlarge}
				className={cn(
					"group absolute top-0 left-0 cursor-grab touch-none",
					!reduceMotion && !lands && !resizing && "transition-[transform] duration-150 ease-out",
					// Dragged (by me or someone else): its previous place does not remain.
					(isDragging || accompanies || othersInFlight) && "pointer-events-none opacity-0",
				)}
				style={{
					width: w,
					height: h,
					// With a finger, the only chosen one rises above its neighbors: its "⋯" sticks out
					// and, covered by the one beside (the hand fan), the tap would read that other one.
					// +1000 still leaves it below the hand curtain (5000) and what is above the table.
					zIndex: (z ?? c.z) + (isOnlySelected && isTouch ? 1000 : 0),
					transform: `translate(${x - w / 2}px, ${y - h / 2}px)`,
					...(depth ? handVars(preset3d) : null),
				}}
			>
				{/* The rotation goes apart from the place: tapping is always animated, even if the card
					    was just dropped and its place lands without sliding. */}
				{recent && c.zone.type === "owned" && c.zone.zone === "battlefield" && (
					<div
						aria-hidden
						className={cn(
							"pointer-events-none absolute inset-0 z-10 rounded-card ring-2 ring-primary/80",
							!reduceMotion && "[animation:recent-glow_2.4s_ease-in-out_infinite]",
						)}
					/>
				)}
				<div
					className={cn(
						"size-full",
						!reduceMotion && "transition-[transform] duration-150 ease-out",
					)}
					style={{
						transform: `rotate(${(c.tapped ? 90 : 0) + spin}deg)`,
						// Untap all: each card goes after the one on its left (the wave).
						transitionDelay: wave !== undefined && !reduceMotion ? `${wave}ms` : undefined,
					}}
				>
					<div ref={plane} className="relative size-full">
						{under}
						<div
							className={cn(
								"relative size-full rounded-card",
								depth
									? cn(
											"transition-[transform,box-shadow,opacity] duration-200 ease-out",
											HAND_3D,
											lift && HAND_3D_HOVER,
										)
									: cn(
											// Phasing out and back fades, instead of blinking.
											"transition-[transform,opacity] duration-150",
											lift && "group-hover:-translate-y-[35%] group-hover:scale-110",
											shadows && "shadow-[0_3px_10px_rgba(0,0,0,0.55)]",
										),
								c.phasedOut && "opacity-40",
								chosen && "ring-2 ring-primary ring-offset-1 ring-offset-black/40",
							)}
							style={
								c.highlighted !== null
									? {
											boxShadow: `0 0 0 3px ${COLORS[c.highlighted] ?? "#fff"}, 0 0 14px ${COLORS[c.highlighted] ?? "#fff"}`,
										}
									: undefined
							}
						>
							<CardImage
								image={visibleFace(c)}
								width={width}
								name={known ? c.origin?.name : undefined}
							/>
							{over}
							{c.zone.type === "owned" && c.zone.zone === "battlefield" && <LinkedMark id={id} />}
							{badges &&
								(c.tapped ? (
									// Tapped, the badges go upright over the visible landscape box, so that they can
									// be read.
									<div
										className="pointer-events-none absolute top-1/2 left-1/2"
										style={{
											width: h,
											height: w,
											transform: "translate(-50%, -50%) rotate(-90deg)",
										}}
									>
										<Badges c={c} me={me} />
									</div>
								) : (
									<Badges c={c} me={me} />
								))}
							{c.revealed && c.zone.type === "owned" && c.zone.zone === "hand" && (
								<span className="pointer-events-none absolute top-1 right-1 rounded-full bg-amber-400 p-0.5 text-black shadow">
									<Icon icon="lucide:eye" className="size-3" />
								</span>
							)}
							{c.faceDown && c.origin && (
								<span className="pointer-events-none absolute right-1 bottom-1 rounded bg-black/70 p-0.5 text-white">
									<Icon icon="lucide:eye" className="size-2.5" />
								</span>
							)}
						</div>
						{above}
					</div>
				</div>
				{isOnlySelected && <CardMenuButton card={ref} low={inPile(c)} />}
			</div>
		</CardMenu>
	);
});

/** Whether it is the top one of a zone at the edge (graveyard, exile, command). */
const inPile = (c: CardView) =>
	c.zone.type === "owned" && c.zone.zone !== "battlefield" && c.zone.zone !== "hand";

/**
 * The chosen card's "⋯" button: opens its menu, like right click or holding it.
 * It is only visible with a finger (`[data-touch]`). It is small on the card
 * but its touch area measures 44 px. `low`: at the bottom of the card, because above
 * the top one of a zone is the zone's name, which opens it (with several commanders, the
 * only way to the others).
 */
function CardMenuButton({
	card,
	low = false,
}: {
	card: React.RefObject<HTMLDivElement | null>;
	low?: boolean;
}) {
	const { t } = useLang();
	const openMenu = useOpenCardMenu();
	return (
		<button
			type="button"
			aria-label={t("Card menu")}
			onPointerDown={(e) => e.stopPropagation()}
			onClick={(e) => {
				e.stopPropagation();
				const r = e.currentTarget.getBoundingClientRect();
				openMenu(card.current, r.left + r.width / 2, r.top + r.height / 2);
			}}
			className={cn(
				low ? "-bottom-1" : "-top-3",
				"absolute -right-3 z-10 hidden size-7 items-center justify-center rounded-full bg-primary text-primary-foreground shadow-lg before:absolute before:-inset-2 before:content-[''] [[data-touch]_&]:flex",
			)}
		>
			<Icon icon="lucide:ellipsis" className="size-4" />
		</button>
	);
}
