import { useEffect, useMemo } from "react";
import { useLang } from "@/components/language-provider";
import type { TableWidth } from "@/lib/image-url";
import { type DroppedCard, dropStillHolds, ghostCards, useLive } from "@/stores/live-store";
import { boardOf, useTable } from "@/stores/table-store";
import { useUi } from "@/stores/ui-store";
import { type BoardLayout, posToPx, type Rect } from "../board-layout";
import { CardImage, GenericCardBack, visibleFace } from "../card-image";

/**
 * Quita lo que ya caducó (un cursor quieto se queda 5 s, una carta soltada
 * espera 0,8 s a que llegue su movimiento). Va una vez en la mesa, no en cada
 * tablero: las miniaturas también dependen de ello.
 */
export function usePurgeLive() {
	useEffect(() => {
		const i = window.setInterval(() => useLive.getState().purgar(performance.now()), 500);
		return () => window.clearInterval(i);
	}, []);
}

/**
 * **Lo que mueven los demás** (E7), sobre el campo que se está mirando: el
 * cursor de cada jugador con su color y su nombre, la carta que arrastra
 * (si no es visible para mí, su dorso) y los aros de aviso. Se mueve con
 * una transición de 100 ms: los datos llegan a 10–20 por segundo y así se
 * ve fluido. No recibe clics (`pointer-events-none`).
 */
export function LiveGhosts({ disp: layout }: { disp: BoardLayout }) {
	const { t } = useLang();
	const active = useUi((s) => s.mesa.movimientoEnVivo);
	const viewing = useTable(boardOf);
	// Se eligen los registros del store (misma referencia mientras no cambian) y
	// la lista se saca aparte: un selector que devuelve tuplas nuevas en cada
	// lectura no lo arregla ni `useShallow` y React entra en bucle (#185).
	const liveGhosts = useLive((s) => s.fantasmas);
	const liveDropped = useLive((s) => s.soltadas);
	const ghosts = useMemo(() => Object.entries(liveGhosts), [liveGhosts]);
	const dropped = useMemo(
		() => Object.entries(liveDropped).filter(([, x]) => x.donde?.tablero === viewing),
		[liveDropped, viewing],
	);
	const pings = useLive((s) => s.senales);
	const players = useTable((s) => s.jugadores);
	const cards = useTable((s) => s.cartas);
	const reduceMotion = useUi((s) => s.mesa.reducirAnimaciones);

	if (!active) return null;
	const transition = reduceMotion ? undefined : "transform 100ms linear";
	return (
		<div className="pointer-events-none absolute inset-0 overflow-hidden" style={{ zIndex: 8500 }}>
			{pings.map((s) => {
				const c = s.carta === null ? undefined : cards[s.carta];
				if (
					!c?.pos ||
					c.zona.tipo !== "de" ||
					c.zona.zona !== "campo" ||
					c.zona.jugador !== viewing
				) {
					return null;
				}
				const p = posToPx(layout.campo, c.pos);
				const color = players[s.jugador]?.color ?? "#e11d48";
				return (
					<div
						key={s.id}
						className="absolute animate-ping rounded-xl border-4"
						style={{
							left: p.x - layout.carta.w * 0.7,
							top: p.y - layout.carta.h * 0.6,
							width: layout.carta.w * 1.4,
							height: layout.carta.h * 1.2,
							borderColor: color,
						}}
					/>
				);
			})}
			{dropped.map(([id, x]) => (
				<DroppedCardView
					key={id}
					id={Number(id)}
					s={x}
					campo={layout.campo}
					w={layout.carta.w}
					h={layout.carta.h}
				/>
			))}
			{ghosts.map(([key, f]) => {
				const player = Number(key);
				if (f.tablero !== viewing) return null;
				const p = posToPx(layout.campo, f);
				const color = players[player]?.color ?? "#e11d48";
				const name = players[player]?.nombre ?? t("Jugador");
				return (
					<div
						key={key}
						className="absolute top-0 left-0 will-change-transform"
						style={{ transform: `translate(${p.x}px, ${p.y}px)`, transition: transition }}
					>
						{ghostCards(f).map((id, i) => (
							<FlyingCard
								key={id}
								id={id}
								w={layout.carta.w}
								h={layout.carta.h}
								// En pila: la primera, abajo del puntero.
								dx={i * 12}
								dy={i * 6}
							/>
						))}
						<span
							className="absolute size-3 -translate-x-1/2 -translate-y-1/2 rounded-full border border-white shadow"
							style={{ background: color }}
						/>
						<span
							className="absolute left-2 top-2 rounded px-1 text-[10px] whitespace-nowrap text-white"
							style={{ background: color }}
						>
							{name}
						</span>
					</div>
				);
			})}
		</div>
	);
}

/** Una carta que otro lleva en la mano, centrada en su puntero (su dorso si no es visible para mí). */
function FlyingCard({
	id,
	w,
	h,
	dx,
	dy,
	ancho: width = 244,
}: {
	id: number;
	w: number;
	h: number;
	dx: number;
	dy: number;
	ancho?: TableWidth;
}) {
	const card = useTable((s) => s.cartas[id]);
	return (
		<div
			className="absolute opacity-80 shadow-xl"
			style={{
				width: w,
				height: h,
				left: -w / 2 + dx,
				top: -h / 2 + dy,
				transform: card?.girada ? "rotate(90deg)" : undefined,
			}}
		>
			{card ? <CardImage imagen={visibleFace(card)} ancho={width} /> : <GenericCardBack />}
		</div>
	);
}

/**
 * **Lo que mueven los demás, sobre la miniatura** de un tablero: sus cursores
 * y las cartas que arrastran por él (en pequeño), igual que en el grande.
 * `campo` es el rectángulo del campo dentro de la miniatura.
 */
export function MiniLiveGhosts({
	jugador: player,
	campo: battlefield,
	ancho: width,
	alto: height,
}: {
	jugador: number;
	campo: Rect;
	ancho: number;
	alto: number;
}) {
	const { t } = useLang();
	const active = useUi((s) => s.mesa.movimientoEnVivo);
	const liveGhosts = useLive((s) => s.fantasmas);
	const liveDropped = useLive((s) => s.soltadas);
	const ghosts = useMemo(
		() => Object.entries(liveGhosts).filter(([, f]) => f.tablero === player),
		[liveGhosts, player],
	);
	const dropped = useMemo(
		() => Object.entries(liveDropped).filter(([, x]) => x.donde?.tablero === player),
		[liveDropped, player],
	);
	const players = useTable((s) => s.jugadores);
	const reduceMotion = useUi((s) => s.mesa.reducirAnimaciones);
	if (!active || (ghosts.length === 0 && dropped.length === 0)) return null;
	const transition = reduceMotion ? undefined : "transform 100ms linear";
	return (
		<div className="pointer-events-none absolute inset-0" style={{ zIndex: 8500 }}>
			{dropped.map(([id, x]) => (
				<DroppedCardView
					key={id}
					id={Number(id)}
					s={x}
					campo={battlefield}
					w={width}
					h={height}
					ancho={146}
				/>
			))}
			{ghosts.map(([key, f]) => {
				const p = posToPx(battlefield, f);
				const color = players[Number(key)]?.color ?? "#e11d48";
				const name = players[Number(key)]?.nombre ?? t("Jugador");
				return (
					<div
						key={key}
						className="absolute top-0 left-0 will-change-transform"
						style={{ transform: `translate(${p.x}px, ${p.y}px)`, transition: transition }}
					>
						{ghostCards(f).map((id, i) => (
							<FlyingCard key={id} id={id} w={width} h={height} dx={i * 3} dy={i * 2} ancho={146} />
						))}
						{/* Como en el tablero grande: en pequeño, un punto sin nombre no se veía. */}
						<span
							className="absolute size-3 -translate-x-1/2 -translate-y-1/2 rounded-full border border-white shadow"
							style={{ background: color }}
						/>
						<span
							className="absolute left-2 top-2 rounded px-1 text-[10px] whitespace-nowrap text-white"
							style={{ background: color }}
						>
							{name}
						</span>
					</div>
				);
			})}
		</div>
	);
}

/**
 * Una carta que otro acaba de soltar: se sigue pintando donde la soltó hasta que
 * llega su movimiento (su sitio de antes no se ve), para que no desaparezca un
 * momento ni se deslice desde allí.
 */
function DroppedCardView({
	id,
	s,
	campo: battlefield,
	w,
	h,
	ancho: width,
}: {
	id: number;
	s: DroppedCard;
	campo: Rect;
	w: number;
	h: number;
	ancho?: TableWidth;
}) {
	const card = useTable((m) => m.cartas[id]);
	if (!card || !s.donde || !dropStillHolds(s, card)) return null;
	const p = posToPx(battlefield, s.donde);
	return (
		<div className="absolute top-0 left-0" style={{ transform: `translate(${p.x}px, ${p.y}px)` }}>
			<FlyingCard id={id} w={w} h={h} dx={0} dy={0} ancho={width} />
		</div>
	);
}
