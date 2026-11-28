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
import { COLORS } from "./colors";
import { handVars, PRESETS_3D } from "./depth";
import { hasHover, useEnlarge } from "./enlarge";
import { useFlip } from "./flip";
import { useNoAnimations } from "./fps";
import { CardMenu } from "./menus/card-menu";
import { useScreen } from "./screen";

export type PressHandler = (e: React.PointerEvent, c: CardView) => void;

/**
 * The 3D effect on the hand (Settings > Table > "3D effect"): the card, leaning
 * back on its bottom edge as if held over the table, with its shadow on the
 * playmat. Whole classes for Tailwind; the depth comes from the preset's
 * variables (`handVars` in `depth.ts`).
 */
export const HAND_3D =
	"origin-bottom [transform:perspective(var(--mano-persp,550px))_rotateX(var(--mano-giro,14deg))] [box-shadow:0_calc(var(--mano-sombra,1)*16px)_calc(var(--mano-sombra,1)*18px)_-6px_rgba(0,0,0,0.7)]";
/** When pointed at, it straightens and rises towards the viewer; the shadow moves away. */
const HAND_3D_HOVER =
	"group-hover:[transform:perspective(var(--mano-persp,550px))_rotateX(0deg)_translateY(-38%)_translateZ(calc(var(--mano-sombra,1)*40px))_scale(1.12)] group-hover:[box-shadow:0_calc(var(--mano-sombra,1)*34px)_calc(var(--mano-sombra,1)*38px)_-8px_rgba(0,0,0,0.6)]";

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
	giro: spin = 0,
	z,
	alPulsar: onPress,
	alDobleClic: onDoubleClick,
	insignias: badges = true,
	levantar: lift = false,
	profundidad: depth = false,
}: {
	id: CardId;
	x: number;
	y: number;
	w: number;
	h: number;
	/** Extra rotation (the hand fan), in degrees. */
	giro?: number;
	z?: number;
	alPulsar: PressHandler;
	alDobleClic?: (c: CardView) => void;
	insignias?: boolean;
	/** Lifts on hover (the hand). */
	levantar?: boolean;
	/** With the 3D effect (the hand): perspective and shadow, and on lifting it rises towards the viewer. */
	profundidad?: boolean;
}) {
	const c = useTable((s) => s.cartas[id]);
	const me = useTable((s) => s.yo);
	const chosen = useTable((s) => s.seleccion.includes(id));
	// The only chosen one carries the menu's "⋯" button (with a finger there is no right click).
	const isOnlySelected = useTable((s) => s.seleccion.length === 1 && s.seleccion[0] === id);
	const { tactil: isTouch } = useFormFactor();
	// With a finger, reading enlarged is a tap (handled by `board.tsx`); entering and leaving, mouse.
	const enlarge = useEnlarge(id, false);
	const pointerKind = useRef("mouse");
	const quality = useUi((s) => s.mesa.calidad);
	const reduceMotion = useNoAnimations();
	// In a replay, how long sliding to the new point lasts (0: right now, without animation).
	const isReplay = useReplay((s) => s.activa !== null);
	const replayAnimationMs = useReplay((s) => s.animarMs);
	const jumps = useReplay((s) => s.saltos);
	const shadows = useUi((s) => s.mesa.sombras);
	const preset3d = useUi((s) => PRESETS_3D[s.mesa.intensidad3d] ?? PRESETS_3D.media);
	// While carried in the hand. Once dropped, `othersInFlight` hides it until it arrives.
	const isDragging = useScreen(
		(s) => !s.arrastre?.soltado && (s.arrastre?.ids.includes(id) ?? false),
	);
	// It goes with a dragged one (attached or stacked): it is seen in the drag until
	// its card arrives, and then it is placed next to it without sliding.
	const accompanies = useScreen((s) => s.arrastre?.con.includes(id) ?? false);
	// Just dropped (here or by someone else): it lands without sliding from where it was.
	const lands = useLive((s) => s.soltadas[id] !== undefined) || accompanies;
	// Someone else is dragging it (or it was just dropped and its move has not arrived):
	// it is not painted in its previous place, the drag is seen and nothing else.
	const othersInFlight = useLive((s) =>
		isInFlight(s, id, () => {
			const c = useTable.getState().cartas[id];
			return originOf(c ?? { zona: null, pos: null });
		}),
	);
	const resizing = useScreen((s) => s.redimensionando);
	const ref = useRef<HTMLDivElement>(null);
	useFlip(
		id,
		ref,
		!reduceMotion && !resizing && (!isReplay || replayAnimationMs > 0),
		`${c?.zona.tipo}${JSON.stringify(c?.zona)}${x}|${y}|${jumps}`,
		isReplay ? { duracion: replayAnimationMs, sinCaducidad: true } : undefined,
	);
	if (!c) return null;
	const width = cardImageWidth(w, quality);
	const known = c.origen !== null && !c.bocaAbajo;
	return (
		<CardMenu c={c}>
			<div
				ref={ref}
				data-carta={id}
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
				<div
					className={cn(
						"size-full",
						!reduceMotion && "transition-[transform] duration-150 ease-out",
					)}
					style={{ transform: `rotate(${(c.girada ? 90 : 0) + spin}deg)` }}
				>
					<div
						className={cn(
							"relative size-full rounded-carta",
							depth
								? cn(
										"transition-[transform,box-shadow] duration-200 ease-out",
										HAND_3D,
										lift && HAND_3D_HOVER,
									)
								: cn(
										"transition-transform",
										lift && "group-hover:-translate-y-[35%] group-hover:scale-110",
										shadows && "shadow-[0_3px_10px_rgba(0,0,0,0.55)]",
									),
							c.faseFuera && "opacity-40",
							chosen && "ring-2 ring-primary ring-offset-1 ring-offset-black/40",
						)}
						style={
							c.resaltada !== null
								? {
										boxShadow: `0 0 0 3px ${COLORS[c.resaltada] ?? "#fff"}, 0 0 14px ${COLORS[c.resaltada] ?? "#fff"}`,
									}
								: undefined
						}
					>
						<CardImage
							imagen={visibleFace(c)}
							ancho={width}
							nombre={known ? c.origen?.nombre : undefined}
						/>
						{badges &&
							(c.girada ? (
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
									<Badges c={c} yo={me} />
								</div>
							) : (
								<Badges c={c} yo={me} />
							))}
						{c.revelada && c.zona.tipo === "de" && c.zona.zona === "mano" && (
							<span className="pointer-events-none absolute top-1 right-1 rounded-full bg-amber-400 p-0.5 text-black shadow">
								<Icon icon="lucide:eye" className="size-3" />
							</span>
						)}
						{c.bocaAbajo && c.origen && (
							<span className="pointer-events-none absolute right-1 bottom-1 rounded bg-black/70 p-0.5 text-white">
								<Icon icon="lucide:eye" className="size-2.5" />
							</span>
						)}
					</div>
				</div>
				{isOnlySelected && <CardMenuButton carta={ref} />}
			</div>
		</CardMenu>
	);
});

/**
 * The chosen card's "⋯" button: opens its menu, like right click or holding it.
 * It is only visible with a finger (`[data-tactil]`). It is small on the card
 * but its touch area measures 44 px.
 */
function CardMenuButton({ carta: card }: { carta: React.RefObject<HTMLDivElement | null> }) {
	const { t } = useLang();
	return (
		<button
			type="button"
			aria-label={t("Card menu")}
			onPointerDown={(e) => e.stopPropagation()}
			onClick={(e) => {
				e.stopPropagation();
				const r = e.currentTarget.getBoundingClientRect();
				card.current?.dispatchEvent(
					new MouseEvent("contextmenu", {
						bubbles: true,
						cancelable: true,
						clientX: r.left + r.width / 2,
						clientY: r.top + r.height / 2,
					}),
				);
			}}
			className="absolute -top-3 -right-3 z-10 hidden size-7 items-center justify-center rounded-full bg-primary text-primary-foreground shadow-lg before:absolute before:-inset-2 before:content-[''] [[data-tactil]_&]:flex"
		>
			<Icon icon="lucide:ellipsis" className="size-4" />
		</button>
	);
}
