import { type ComponentProps, memo, useRef } from "react";
import type { CardId } from "@/bindings/CardId";
import type { CardView } from "@/bindings/CardView";
import type { PlayerId } from "@/bindings/PlayerId";
import type { PlayerView } from "@/bindings/PlayerView";
import type { Team } from "@/bindings/Team";
import { ContextualContent } from "@/components/contextual-content";
import { Icon } from "@/components/icon";
import { useLang } from "@/components/language-provider";
import {
	ContextMenu,
	ContextMenuItem,
	ContextMenuSeparator,
	ContextMenuTrigger,
} from "@/components/ui/context-menu";
import { tableUrl } from "@/lib/image-url";
import { cn } from "@/lib/utils";
import { isInFlight, originOf, useLive } from "@/stores/live-store";
import { useNet } from "@/stores/net-store";
import { useOriginals } from "@/stores/originals-store";
import { useReplay } from "@/stores/replay-store";
import { cardsIn, countIn, NONE, useTable } from "@/stores/table-store";
import { useUi } from "@/stores/ui-store";
import { sharedZone, zoneOf } from "./actions";
import { attackersOf } from "./arrow-logic";
import { Badges } from "./badges";
import { fan, layoutBoard, posToPx } from "./board-layout";
import { CardImage, GenericCardBack, visibleFace } from "./card-image";
import { ChatBubble, PingBadge } from "./chat";
import { enlargeHandlers } from "./enlarge";
import { battlefieldSpots } from "./field-spots";
import { useFlip, useSlide } from "./flip";
import { useNoAnimations } from "./fps";
import { revealedTopCard } from "./library-top";
import { sendPing } from "./live/emit";
import { MiniLiveGhosts } from "./live/ghosts";
import { LatencyBadge } from "./net/net-status";
import { toggleOriginals } from "./originals";
import { LifeOptions } from "./player-life";
import { PlayerMarks } from "./player-marks";
import { useScreen } from "./screen";
import { MINIATURE_MS, sameList, useSlowTable } from "./slow-store";
import { chooseCard, choosePlayer } from "./targeting";
import { viewPlayer } from "./viewing";

/** Cada cuántos ms se mira la mesa para las miniaturas durante una repetición. */
const REPLAY_MS = 30;

/**
 * Una carta de una miniatura. En una repetición se **desliza** hasta su sitio
 * nuevo (también de una zona a otra), igual que en el tablero grande, a la
 * escala de la miniatura; fuera de ella, es un `span` sin más.
 */
function Sliding({
	carta: card,
	ambito: scope,
	sitio: positions,
	className,
	...rest
}: {
	carta: CardId;
	/** De qué escala es: el sitio de una miniatura no vale para otra de otro tamaño. */
	ambito: string;
	/** Cambia cuando la carta cambia de sitio. */
	sitio: string;
} & ComponentProps<"span">) {
	const ref = useRef<HTMLSpanElement>(null);
	const replaying = useReplay((s) => s.activa !== null);
	const ms = useSlide();
	const jumps = useReplay((s) => s.saltos);
	const reduceMotion = useNoAnimations();
	useFlip(card, ref, !reduceMotion && (!replaying || ms > 0), `${positions}|${jumps}`, {
		duracion: replaying && ms > 0 ? ms : undefined,
		ambito: scope,
		sinCaducidad: replaying,
	});
	return (
		<span
			ref={ref}
			// Girar también se anima en la otra mesa, igual que en la propia.
			className={cn(!reduceMotion && "transition-[transform] duration-150 ease-out", className)}
			{...rest}
		/>
	);
}

/** Alto de la cabecera (nombre y vida) de una miniatura, en px. */
const HEADER = 20;
/** Por debajo de este alto, la miniatura no pinta el campo, solo los números. */
const MIN_HEIGHT_WITH_BATTLEFIELD = 64;
/**
 * A partir de este ancho y alto la otra mesa se pinta **a la misma escala que
 * la propia** (`LecturaGrande`): en «dos tableros» cada uno ocupa media
 * pantalla y no tiene sentido enseñar cartas de 40 px.
 */
const LARGE_WIDTH = 420;
const LARGE_HEIGHT = 340;

type MiniData = {
	j: PlayerView | undefined;
	campo: CardView[];
	mano: number;
	/** Las cartas de la mano que este mirador ve (la de un compañero); el resto, reversos. */
	manoVista: CardView[];
	biblioteca: number;
	/** La de arriba, si está boca arriba (revelada). */
	arribaBiblioteca: CardView | null;
	/** La de arriba de cada zona a la vista (la última de la lista) y cuántas hay. */
	cementerio: MiniTop;
	exilio: MiniTop;
	mando: MiniTop;
	activo: boolean;
	equipo: Team | undefined;
};

type MiniTop = { carta: CardView | null; n: number };

/** Lo que enseña la miniatura de `jugador`, sacado de la mesa. */
export function miniData(
	m: Pick<ReturnType<typeof useTable.getState>, "jugadores" | "zonas" | "cartas" | "general">,
	player: PlayerId,
): MiniData {
	const j = m.jugadores[player];
	const battlefield: CardView[] = [];
	for (const id of cardsIn(m, zoneOf(player, "campo"))) {
		const c = m.cartas[id];
		if (c) battlefield.push(c);
	}
	const seenHand: CardView[] = [];
	for (const id of cardsIn(m, zoneOf(player, "mano"))) {
		const c = m.cartas[id];
		if (c) seenHand.push(c);
	}
	const top = (zone: "cementerio" | "exilio" | "mando"): MiniTop => {
		const ids = cardsIn(m, zoneOf(player, zone));
		const id = ids[ids.length - 1];
		return {
			carta: id !== undefined ? (m.cartas[id] ?? null) : null,
			n: countIn(m, zoneOf(player, zone)),
		};
	};
	return {
		j,
		campo: battlefield,
		cementerio: top("cementerio"),
		exilio: top("exilio"),
		mando: top("mando"),
		mano: countIn(m, zoneOf(player, "mano")),
		manoVista: seenHand,
		biblioteca: countIn(m, zoneOf(player, "biblioteca")),
		arribaBiblioteca: revealedTopCard(m, player),
		activo: m.general?.turno.activo === player,
		equipo: j?.equipo != null ? m.general?.equipos.find((e) => e.id === j.equipo) : undefined,
	};
}

function sameTop(a: MiniTop, b: MiniTop): boolean {
	return a.carta === b.carta && a.n === b.n;
}

/** Dos lecturas de la misma miniatura que se pintarían igual. */
export function sameMiniData(a: MiniData, b: MiniData): boolean {
	return (
		a.j === b.j &&
		a.mano === b.mano &&
		sameList(a.manoVista, b.manoVista) &&
		a.biblioteca === b.biblioteca &&
		a.arribaBiblioteca === b.arribaBiblioteca &&
		sameTop(a.cementerio, b.cementerio) &&
		sameTop(a.exilio, b.exilio) &&
		sameTop(a.mando, b.mando) &&
		a.activo === b.activo &&
		a.equipo === b.equipo &&
		sameList(a.campo, b.campo)
	);
}

/**
 * **El tablero de otro jugador, en pequeño**: su nombre y vida, cuántas cartas
 * tiene en la mano y la biblioteca y, debajo, su campo a escala. No se puede
 * tocar nada: pulsarlo pasa a mirar a ese jugador. Se pone al día como mucho
 * 10 veces por segundo y sin animaciones, para que 9 miniaturas no frenen el
 * tablero grande.
 */
export const MiniBoard = memo(function MiniBoard({
	jugador: player,
	w,
	h,
}: {
	jugador: PlayerId;
	w: number;
	h: number;
}) {
	const { t } = useLang();
	// En una repetición se mira la mesa casi al momento: el deslizamiento de las
	// cartas empieza con el paso, no hasta 100 ms después.
	const replaying = useReplay((s) => s.activa !== null);
	const d = useSlowTable(
		(m) => miniData(m, player),
		sameMiniData,
		replaying ? REPLAY_MS : MINIATURE_MS,
	);
	const online = useNet((s) => s.papel !== null);
	const spectator = useNet((s) => s.papel === "espectador");
	const pinged = useLive((s) => s.senales.some((x) => x.a === player));
	const originals = useOriginals((s) => s.modos[player]);
	const mode = useScreen((s) => s.modo);
	// Cuántas flechas de ataque le apuntan (a él o a sus cartas).
	const attackers = useTable((s) => attackersOf(s.general?.flechas ?? NONE, s.cartas, player));
	// Con algo en la pila y el turno de quien miro, esta mesa puede responder.
	const respondable = useTable(
		(s) =>
			!online &&
			!d.activo &&
			s.yo !== null &&
			s.yo === s.general?.turno.activo &&
			countIn(s, sharedZone("pila")) > 0,
	);
	const j = d.j;
	if (!j) return null;
	const color = d.equipo?.color ?? j.color;
	const life = d.equipo?.vidaCompartida ?? j.vida;
	const eliminated = j.eliminado !== null;
	const withBattlefield = h >= MIN_HEIGHT_WITH_BATTLEFIELD;
	const large = w >= LARGE_WIDTH && h >= LARGE_HEIGHT;
	const battlefield = { x: 0, y: HEADER, w, h: Math.max(0, h - HEADER) };
	const width = Math.max(14, Math.min(44, w / 10));
	const height = (width * 88) / 63;
	return (
		<ContextMenu>
			<ContextMenuTrigger asChild>
				<button
					type="button"
					onClick={(e) => {
						// Eligiendo objetivo: la flecha va a este jugador (adjuntar pide una carta,
						// y pulsar el fondo no cambia de mesa a mitad de elegir).
						if (mode) {
							choosePlayer(player, t);
							return;
						}
						// Alt + clic: un aro de aviso sobre el jugador, en todas las pantallas.
						if (e.altKey && online) sendPing(null, player);
						else void viewPlayer(player);
					}}
					aria-label={j.nombre}
					className={cn(
						"relative isolate block size-full overflow-hidden rounded-md border-2 bg-black/50 text-left text-white",
						d.activo && "ring-2 ring-primary",
						eliminated && "opacity-50",
						pinged && "animate-pulse ring-2 ring-primary",
						mode?.tipo === "flecha" && "cursor-crosshair ring-2 ring-primary",
					)}
					style={{ borderColor: color }}
				>
					{withBattlefield && j.tapete && tableUrl(j.tapete, 745) && (
						<img
							src={tableUrl(j.tapete, 745) ?? undefined}
							alt=""
							draggable={false}
							className="pointer-events-none absolute inset-0 -z-10 size-full object-cover opacity-70"
						/>
					)}
					<ChatBubble jugador={player} className="absolute bottom-1 left-1" />
					{respondable && !mode && (
						<span className="pointer-events-none absolute inset-x-0 bottom-1 z-[9500] flex justify-center">
							<span className="flex animate-pulse items-center gap-1 rounded-full bg-primary px-2 py-0.5 text-[10px] font-semibold text-primary-foreground shadow-lg">
								<Icon icon="lucide:reply" className="size-3" />
								{t("Hay algo en la pila: ¿responder?")}
							</span>
						</span>
					)}
					<span
						className="absolute inset-x-0 top-0 flex items-center gap-1.5 px-1.5 text-[11px] leading-none"
						style={{ height: HEADER, background: `${color}${d.activo ? "dd" : "66"}` }}
					>
						{eliminated && <Icon icon="game-icons:death-skull" className="size-3 shrink-0" />}
						{d.activo && (
							<span
								role="img"
								aria-label={t("Tiene el turno")}
								className="flex shrink-0 items-center rounded-sm bg-primary p-0.5 text-primary-foreground"
							>
								<Icon icon="lucide:play" className="size-2.5" />
							</span>
						)}
						<span className="min-w-0 flex-1 truncate font-medium">{j.nombre}</span>
						<PingBadge jugador={player} />
						{online && <LatencyBadge id={player} />}
						{originals && (
							<Icon icon="lucide:languages" className="size-3 shrink-0 text-white/60" />
						)}
						{attackers > 0 && (
							<span
								className="flex shrink-0 items-center gap-0.5 rounded-sm bg-rose-600 px-1 py-0.5 font-semibold tabular-nums"
								aria-label={t("Ataques contra {nombre}: {cuantos}", {
									nombre: j.nombre,
									cuantos: attackers,
								})}
							>
								<Icon icon="game-icons:crossed-swords" className="size-3" />
								{attackers}
							</span>
						)}
						<PlayerMarks jugador={player} pequeno />
						<span className="flex shrink-0 items-center gap-0.5 tabular-nums">
							<Icon icon="game-icons:hearts" className="size-3" />
							{life}
						</span>
						{w >= 120 && (
							<>
								<span
									className="flex shrink-0 items-center gap-0.5 tabular-nums"
									aria-label={t("Mano")}
								>
									<Icon icon="lucide:hand" className="size-3" />
									{d.mano}
								</span>
								<span
									className="flex shrink-0 items-center gap-0.5 tabular-nums"
									aria-label={t("Biblioteca")}
								>
									<Icon icon="game-icons:card-draw" className="size-3" />
									{d.biblioteca}
								</span>
							</>
						)}
					</span>
					{withBattlefield && large && <EnlargedCard d={d} w={w} h={h} />}
					{withBattlefield && !large && d.mano > 0 && <MiniHand d={d} w={w} ancho={width} />}
					{withBattlefield && !large && <MiniZones d={d} w={w} h={h} ancho={width} />}
					{withBattlefield &&
						!large &&
						d.campo.map((c) => {
							if (!c.pos || c.adjuntaA !== null || c.agrupadaBajo !== null) return null;
							// Si alguien la está arrastrando, se ve el arrastre y no su sitio de antes.
							if (isInFlight(useLive.getState(), c.id, () => originOf(c))) return null;
							const p = posToPx(battlefield, c.pos);
							return (
								<Sliding
									key={c.id}
									carta={c.id}
									ambito="mini"
									sitio={`campo|${p.x}|${p.y}|${c.girada}`}
									className="absolute block"
									style={{
										left: p.x - width / 2,
										top: p.y - height / 2,
										width: width,
										height: height,
										zIndex: c.z,
										transform: c.girada ? "rotate(90deg)" : undefined,
									}}
									{...enlargeHandlers(c.id, false)}
								>
									<CardImage imagen={visibleFace(c)} ancho={146} />
								</Sliding>
							);
						})}
					{withBattlefield && (
						<MiniLiveGhosts jugador={player} campo={battlefield} ancho={width} alto={height} />
					)}
				</button>
			</ContextMenuTrigger>
			<ContextualContent className="w-64 text-xs">
				{!replaying && !spectator && (
					<>
						<LifeOptions jugador={player} />
						<ContextMenuSeparator />
					</>
				)}
				<ContextMenuItem onSelect={() => toggleOriginals(player)}>
					<Icon icon="lucide:languages" />
					{originals ? "✓ " : ""}
					{t("Cartas originales en mi idioma")}
				</ContextMenuItem>
			</ContextualContent>
		</ContextMenu>
	);
});

/** Lo que se ve de una carta de la mano de una miniatura: su cara, o el reverso. */
function HandFace({
	carta: card,
	dorso: cardBack,
}: {
	carta: CardView | undefined;
	dorso: PlayerView["dorso"] | null;
}) {
	if (card) return <CardImage imagen={visibleFace(card)} ancho={146} />;
	return cardBack ? <CardImage imagen={cardBack} ancho={146} /> : <GenericCardBack />;
}

/** La transición con la que un reverso de la mano se recoloca en el abanico (en una repetición). */
function fanTransition(ms: number): string | undefined {
	return ms > 0
		? `left ${ms}ms ease-in-out, top ${ms}ms ease-in-out, transform ${ms}ms ease-in-out`
		: undefined;
}

/** Tope de reversos que se dibujan en la franja de la mano de una miniatura. */
const MAX_MINI_HAND = 20;

/**
 * La mano de un jugador en pequeño, abajo de su miniatura: **siempre se ve**,
 * con el reverso del deck de ese jugador (el elegido o el genérico) aunque la
 * carta sea de doble cara, para que nadie sepa qué tiene. Solo las cartas que
 * este mirador puede ver de verdad (la mano de un compañero de equipo) salen
 * boca arriba; esas las decide el motor.
 */
function MiniHand({ d, w, ancho: width }: { d: MiniData; w: number; ancho: number }) {
	const n = Math.min(d.mano, MAX_MINI_HAND);
	const cw = Math.max(12, Math.min(width, 30));
	const ch = (cw * 88) / 63;
	const band = ch * 0.62;
	// El mismo abanico que la mano grande, a escala: el arco y el giro se
	// reducen con el tamaño de la carta para que se note sin torcerla mucho.
	const scale = ch / 90;
	const pos = fan({ x: 0, y: 0, w: w - 8, h: ch }, n, { w: cw, h: ch }).map((p) => ({
		x: p.x + 4,
		y: ch / 2 + (p.y - ch / 2) * scale,
		giro: p.giro,
	}));
	const cardBack = d.j?.dorso ?? null;
	const areOpen = d.manoVista.length > 0;
	const ms = useSlide();
	return (
		<span
			className="pointer-events-none absolute inset-x-0 bottom-0 z-[9000] block bg-black/55"
			style={{ height: band + 4 }}
			data-mano={areOpen ? "abierta" : "oculta"}
		>
			{Array.from({ length: n }, (_, i) => {
				// De la mano abierta, las que se ven; si faltan, reversos.
				const c = d.manoVista[i];
				const style = {
					left: (pos[i]?.x ?? 0) - cw / 2,
					top: (pos[i]?.y ?? ch / 2) - ch / 2 + 2,
					width: cw,
					height: ch,
					transform: `rotate(${pos[i]?.giro ?? 0}deg)`,
				};
				const classes = "absolute block overflow-hidden rounded-[2px]";
				// Las que se ven llevan su id y se deslizan desde donde estaban; los
				// reversos solo recolocan el abanico.
				return c ? (
					<Sliding
						key={c.id}
						carta={c.id}
						ambito="mini"
						sitio={`mano|${style.left}|${style.top}`}
						className={classes}
						style={style}
					>
						<HandFace carta={c} dorso={cardBack} />
					</Sliding>
				) : (
					<span
						key={`r${i}`}
						className={classes}
						style={{ ...style, transition: fanTransition(ms) }}
					>
						<HandFace carta={c} dorso={cardBack} />
					</span>
				);
			})}
		</span>
	);
}

/**
 * Las zonas de un jugador en pequeño, como en el tablero grande: el mando, la
 * biblioteca (con su reverso) y el cementerio y el exilio con la carta de
 * arriba boca arriba (si se ve), cada una con cuántas tiene. En una
 * miniatura ancha van en fila abajo a la derecha, con su nombre, como en tu
 * tablero; en una estrecha, en columna a la derecha.
 */
function MiniZones({
	d,
	w,
	h,
	ancho: width,
}: {
	d: MiniData;
	w: number;
	h: number;
	ancho: number;
}) {
	const { t } = useLang();
	// Mientras una carta se desliza hasta una zona, no se recorta por su marco.
	const sliding = useSlide() > 0;
	const zones: {
		clave: string;
		nombre: string;
		carta: CardView | null;
		n: number;
		dorso?: boolean;
	}[] = [];
	if (d.mando.n > 0) zones.push({ clave: "mando", nombre: t("Mando"), ...d.mando });
	zones.push({
		clave: "biblioteca",
		nombre: t("Biblioteca"),
		carta: d.arribaBiblioteca,
		n: d.biblioteca,
		dorso: d.arribaBiblioteca === null,
	});
	zones.push({ clave: "cementerio", nombre: t("Cementerio"), ...d.cementerio });
	zones.push({ clave: "exilio", nombre: t("Exilio"), ...d.exilio });
	const inRow = w >= ZONES_ROW;
	const maxHeight = (Math.max(14, Math.min(width * 1.1, 40)) * 88) / 63;
	let th: number;
	if (inRow) {
		th = Math.min(maxHeight, (h - HEADER) * 0.3);
	} else {
		// Lo que queda entre la cabecera y la franja de la mano.
		const handCardWidth = Math.max(12, Math.min(width, 30));
		const band = d.mano > 0 ? ((handCardWidth * 88) / 63) * 0.62 + 4 : 0;
		const gap = h - HEADER - band - 6;
		th = Math.min(maxHeight, (gap - (zones.length - 1) * 3) / zones.length);
	}
	if (th < 14) return null;
	const tw = (th * 63) / 88;
	const withName = inRow && th >= 34;
	return (
		<span
			className={cn(
				"pointer-events-none absolute z-[9100] flex gap-[3px]",
				inRow ? "right-1.5 bottom-1.5 items-end" : "right-1 flex-col",
			)}
			style={inRow ? undefined : { top: HEADER + 3 }}
		>
			{zones.map((z) => (
				<span key={z.clave} className="flex flex-col items-center gap-0.5">
					{withName && (
						<span className="text-[8px] leading-none whitespace-nowrap text-white/70">
							{z.nombre}
						</span>
					)}
					<span
						className={cn(
							"pointer-events-auto relative block rounded-[2px] border border-dashed border-white/25 bg-black/50",
							!sliding && "overflow-hidden",
						)}
						style={{ width: tw, height: th }}
						aria-label={`${z.nombre}: ${z.n}`}
						data-zona={z.clave}
						{...(z.carta ? enlargeHandlers(z.carta.id, false) : {})}
					>
						{z.dorso && z.n > 0 ? (
							d.j?.dorso ? (
								<CardImage imagen={d.j.dorso} ancho={146} />
							) : (
								<GenericCardBack />
							)
						) : z.carta ? (
							<Sliding
								key={z.carta.id}
								carta={z.carta.id}
								ambito="mini"
								sitio={`zona|${z.clave}`}
								className="block size-full"
							>
								<CardImage imagen={visibleFace(z.carta)} ancho={146} />
							</Sliding>
						) : null}
						{z.n > 0 && (
							<span className="absolute right-0 bottom-0 rounded-tl-[2px] bg-black/75 px-0.5 text-[9px] leading-none tabular-nums">
								{z.n}
							</span>
						)}
					</span>
				</span>
			))}
		</span>
	);
}

/** ¿El clic viene de un dedo? */
function isTap(e: React.MouseEvent): boolean {
	return (e.nativeEvent as PointerEvent).pointerType === "touch";
}

/** Desde este ancho, las zonas de una miniatura van en fila (como en tu tablero). */
const ZONES_ROW = 400;

/**
 * **La otra mesa, a la escala de la propia** (solo se mira): el campo con las
 * cartas del mismo tamaño que en el tablero grande (`disponer`, `puestosDelCampo`:
 * la misma geometría), con sus contadores y su fuerza y resistencia, la mano
 * en abanico (siempre sus reversos, salvo lo que este mirador puede ver), y
 * las zonas con la carta de arriba. Pulsarla pasa a mirar a ese jugador.
 */
function EnlargedCard({ d, w, h }: { d: MiniData; w: number; h: number }) {
	const { t } = useLang();
	const reduceMotion = useNoAnimations();
	const sizePercent = useUi((s) => s.mesa.tamanoCartas);
	const ms = useSlide();
	const height = Math.max(0, h - HEADER);
	const layout = layoutBoard(w, height, sizePercent);
	const cardBack = d.j?.dorso ?? null;
	const backImage = cardBack ? <CardImage imagen={cardBack} ancho={244} /> : <GenericCardBack />;
	const cards: Record<number, CardView> = {};
	for (const c of d.campo) cards[c.id] = c;
	const { puestos: spots } = battlefieldSpots(
		d.campo.map((c) => c.id),
		cards,
		layout,
	);
	// La mano: reversos, y boca arriba las que este mirador ve de verdad.
	const n = Math.min(d.mano, 30);
	const pos = fan(layout.mano, n, layout.cartaPequena);
	const zones: {
		clave: string;
		nombre: string;
		carta: CardView | null;
		n: number;
		dorso?: boolean;
	}[] = [];
	if (d.mando.n > 0) zones.push({ clave: "mando", nombre: t("Mando"), ...d.mando });
	zones.push({
		clave: "biblioteca",
		nombre: t("Biblioteca"),
		carta: d.arribaBiblioteca,
		n: d.biblioteca,
		dorso: d.arribaBiblioteca === null,
	});
	zones.push({ clave: "cementerio", nombre: t("Cementerio"), ...d.cementerio });
	zones.push({ clave: "exilio", nombre: t("Exilio"), ...d.exilio });
	return (
		<div className="pointer-events-none absolute inset-x-0 bottom-0" style={{ top: HEADER }}>
			{d.campo.map((c) => {
				const p = spots.get(c.id);
				if (!p) return null;
				if (isInFlight(useLive.getState(), c.id, () => originOf(c))) return null;
				const { w: cw, h: ch } = layout.carta;
				return (
					<Sliding
						key={c.id}
						carta={c.id}
						ambito="lectura"
						sitio={`campo|${p.x}|${p.y}`}
						className="pointer-events-auto absolute block"
						style={{
							left: p.x - cw / 2,
							top: p.y - ch / 2,
							width: cw,
							height: ch,
							zIndex: p.z ?? c.z,
						}}
						onClick={(e) => {
							// Con una flecha o un adjuntar en marcha, la carta es el objetivo.
							if (chooseCard(c, t)) e.stopPropagation();
							// Con el dedo, tocar una carta de esta mesa grande la lee (no cambia de mesa).
							else if (isTap(e)) e.stopPropagation();
						}}
						{...enlargeHandlers(c.id)}
					>
						<span
							className={cn(
								"absolute inset-0 block overflow-hidden rounded-carta shadow-[0_3px_10px_rgba(0,0,0,0.55)]",
								!reduceMotion && "transition-[transform] duration-150 ease-out",
							)}
							style={{ transform: c.girada ? "rotate(90deg)" : undefined }}
						>
							<CardImage imagen={visibleFace(c)} ancho={244} nombre={c.origen?.nombre} />
						</span>
						<Badges c={c} yo={null} />
					</Sliding>
				);
			})}
			{Array.from({ length: n }, (_, i) => {
				const p = pos[i];
				if (!p) return null;
				const visible = d.manoVista[i];
				const style = {
					left: p.x - layout.cartaPequena.w / 2,
					top: p.y - layout.cartaPequena.h / 2,
					width: layout.cartaPequena.w,
					height: layout.cartaPequena.h,
					transform: `rotate(${p.giro}deg)`,
					zIndex: 1000 + i,
				};
				const classes =
					"absolute block overflow-hidden rounded-carta shadow-[0_3px_10px_rgba(0,0,0,0.55)]";
				return visible ? (
					<Sliding
						key={visible.id}
						carta={visible.id}
						ambito="lectura"
						sitio={`mano|${style.left}|${style.top}`}
						className={classes}
						style={style}
					>
						<CardImage imagen={visibleFace(visible)} ancho={244} />
					</Sliding>
				) : (
					<span
						key={`r${i}`}
						className={classes}
						style={{ ...style, transition: fanTransition(ms) }}
					>
						{backImage}
					</span>
				);
			})}
			{zones.map((z) => {
				const r = layout.zonas[z.clave as keyof typeof layout.zonas];
				return r ? (
					<span
						key={z.clave}
						className="pointer-events-auto absolute flex flex-col items-center"
						style={{ left: r.x, top: r.y - 16, width: r.w, height: r.h + 16 }}
						onClick={(e) => z.carta && isTap(e) && e.stopPropagation()}
						{...(z.carta ? enlargeHandlers(z.carta.id) : {})}
					>
						<span className="h-4 text-[10px] whitespace-nowrap text-white/80">
							{z.nombre}
							{z.n > 0 ? ` · ${z.n}` : ""}
						</span>
						<span
							className={cn(
								"relative block w-full flex-1 rounded-carta border border-dashed border-white/25 bg-black/20",
								ms === 0 && "overflow-hidden",
							)}
						>
							{z.dorso && z.n > 0 ? (
								backImage
							) : z.carta ? (
								<Sliding
									key={z.carta.id}
									carta={z.carta.id}
									ambito="lectura"
									sitio={`zona|${z.clave}`}
									className="block size-full"
								>
									<CardImage imagen={visibleFace(z.carta)} ancho={244} />
								</Sliding>
							) : null}
						</span>
					</span>
				) : null;
			})}
		</div>
	);
}
