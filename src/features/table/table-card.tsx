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
 * El efecto 3D en la mano (Ajustes > Mesa > «Efecto 3D»): la carta, echada hacia
 * atrás sobre su borde de abajo como si se sostuviera sobre la mesa, con su
 * sombra en el tapete. Clases enteras para Tailwind; la profundidad sale de las
 * variables del preset (`varsMano` en `profundidad.ts`).
 */
export const HAND_3D =
	"origin-bottom [transform:perspective(var(--mano-persp,550px))_rotateX(var(--mano-giro,14deg))] [box-shadow:0_calc(var(--mano-sombra,1)*16px)_calc(var(--mano-sombra,1)*18px)_-6px_rgba(0,0,0,0.7)]";
/** Al señalarla, se endereza y sube hacia quien mira; la sombra se aleja. */
const HAND_3D_HOVER =
	"group-hover:[transform:perspective(var(--mano-persp,550px))_rotateX(0deg)_translateY(-38%)_translateZ(calc(var(--mano-sombra,1)*40px))_scale(1.12)] group-hover:[box-shadow:0_calc(var(--mano-sombra,1)*34px)_calc(var(--mano-sombra,1)*38px)_-8px_rgba(0,0,0,0.6)]";

/**
 * El ancho de imagen de una carta del campo que mide `w` px: el mismo para la
 * carta y para su copia arrastrada (otro ancho es otra URL, otra carga y un
 * parpadeo al soltar).
 */
export function cardImageWidth(w: number, quality: 146 | 244 | 488): 146 | 244 | 488 {
	return quality === 488 || w > 200 ? 488 : w > 120 ? 244 : quality;
}

/**
 * **Una carta en la mesa**, en su sitio (`x`, `y`: el centro en píxeles del
 * tablero). La imagen va al ancho que diga Ajustes > Mesa; girada, boca
 * abajo (con el dorso), con sus insignias y su menú. Se repinta solo si
 * cambia ella (`memo` y el selector de su id en el store).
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
	/** Giro extra (el abanico de la mano), en grados. */
	giro?: number;
	z?: number;
	alPulsar: PressHandler;
	alDobleClic?: (c: CardView) => void;
	insignias?: boolean;
	/** Se levanta al pasar el ratón (la mano). */
	levantar?: boolean;
	/** Con el efecto 3D (la mano): perspectiva y sombra, y al levantarse sube hacia quien mira. */
	profundidad?: boolean;
}) {
	const c = useTable((s) => s.cartas[id]);
	const me = useTable((s) => s.yo);
	const chosen = useTable((s) => s.seleccion.includes(id));
	// La única elegida lleva el botón «⋯» del menú (con el dedo no hay clic derecho).
	const isOnlySelected = useTable((s) => s.seleccion.length === 1 && s.seleccion[0] === id);
	const { tactil: isTouch } = useFormFactor();
	// Con el dedo, leer en grande es un toque (lo gestiona `tablero.tsx`); entrar y salir, del ratón.
	const enlarge = useEnlarge(id, false);
	const pointerKind = useRef("mouse");
	const quality = useUi((s) => s.mesa.calidad);
	const reduceMotion = useNoAnimations();
	// En una repetición, lo que dura deslizarse al punto nuevo (0: ahora mismo, sin animar).
	const isReplay = useReplay((s) => s.activa !== null);
	const replayAnimationMs = useReplay((s) => s.animarMs);
	const jumps = useReplay((s) => s.saltos);
	const shadows = useUi((s) => s.mesa.sombras);
	const preset3d = useUi((s) => PRESETS_3D[s.mesa.intensidad3d] ?? PRESETS_3D.media);
	// Mientras se lleva en la mano. Ya soltada, la oculta `enVueloAjeno` hasta que llega.
	const isDragging = useScreen(
		(s) => !s.arrastre?.soltado && (s.arrastre?.ids.includes(id) ?? false),
	);
	// Va con una arrastrada (adjunta o amontonada): se ve en el arrastre hasta que
	// su carta llega, y entonces se coloca junto a ella sin deslizarse.
	const accompanies = useScreen((s) => s.arrastre?.con.includes(id) ?? false);
	// Acaba de soltarse (aquí o por otro): aterriza sin deslizarse desde donde estaba.
	const lands = useLive((s) => s.soltadas[id] !== undefined) || accompanies;
	// Otro la arrastra (o se acaba de soltar y aún no llega su movimiento):
	// no se pinta en su sitio de antes, se ve el arrastre y nada más.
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
				// El doble toque lo detecta `tablero.tsx`; el `dblclick` del dedo no es fiable.
				onDoubleClick={() => hasHover(pointerKind.current) && onDoubleClick?.(c)}
				{...enlarge}
				className={cn(
					"group absolute top-0 left-0 cursor-grab touch-none",
					!reduceMotion && !lands && !resizing && "transition-[transform] duration-150 ease-out",
					// Arrastrada (por mí o por otro): no queda su sitio de antes.
					(isDragging || accompanies || othersInFlight) && "pointer-events-none opacity-0",
				)}
				style={{
					width: w,
					height: h,
					// Con el dedo, la única elegida sube por encima de sus vecinas: su «⋯» sobresale
					// y, tapado por la de al lado (el abanico de la mano), el toque leería esa otra.
					// +1000 la deja aún bajo la cortina de la mano (5000) y lo de encima de la mesa.
					zIndex: (z ?? c.z) + (isOnlySelected && isTouch ? 1000 : 0),
					transform: `translate(${x - w / 2}px, ${y - h / 2}px)`,
					...(depth ? handVars(preset3d) : null),
				}}
			>
				{/* El giro va aparte del sitio: girar siempre se anima, aunque la carta
				    acabe de soltarse y su sitio aterrice sin deslizarse. */}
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
								// Girada, las insignias van derechas sobre la caja apaisada
								// que se ve, para que se lean.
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
 * El botón «⋯» de la carta elegida: abre su menú, como el clic derecho o
 * mantenerla pulsada. Solo se ve con el dedo (`[data-tactil]`). Es pequeño en
 * la carta pero su zona táctil mide 44 px.
 */
function CardMenuButton({ carta: card }: { carta: React.RefObject<HTMLDivElement | null> }) {
	const { t } = useLang();
	return (
		<button
			type="button"
			aria-label={t("Menú de la carta")}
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
