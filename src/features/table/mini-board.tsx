import { type ComponentProps, memo, useRef } from "react";
import type { CardId } from "@/bindings/CardId";
import type { CardView } from "@/bindings/CardView";
import type { PlayerId } from "@/bindings/PlayerId";
import type { PlayerView } from "@/bindings/PlayerView";
import type { Team } from "@/bindings/Team";
import { ContextualContent } from "@/components/contextual-content";
import { Icon } from "@/components/icon";
import { useLang } from "@/components/language-provider";
import { ContextMenu, ContextMenuTrigger } from "@/components/ui/context-menu";
import { tableUrl } from "@/lib/image-url";
import { cn } from "@/lib/utils";
import { isInFlight, originOf, useLive } from "@/stores/live-store";
import { useNet } from "@/stores/net-store";
import { useOriginals } from "@/stores/originals-store";
import { useReplay } from "@/stores/replay-store";
import { cardsIn, countIn, NONE, type Table, useTable } from "@/stores/table-store";
import { useUi } from "@/stores/ui-store";
import { sharedZone, zoneOf } from "./actions";
import { attackersOf } from "./arrow-logic";
import { Badges, ShownMark } from "./badges";
import { cardToPx, fan, layoutBoard, type ScreenZone } from "./board-layout";
import { CardImage, GenericCardBack, visibleFace } from "./card-image";
import { MiniCue, useCardPlane } from "./card-plane";
import { ChatBubble, PingBadge } from "./chat";
import { enlargeHandlers } from "./enlarge";
import { fallenClasses } from "./fallen";
import { battlefieldSpots } from "./field-spots";
import { useFlip, useSlide } from "./flip";
import { useNoAnimations } from "./fps";
import { revealedTopCard } from "./library-top";
import { sendPing } from "./live/emit";
import { MiniLiveGhosts } from "./live/ghosts";
import { LatencyBadge } from "./net/net-status";
import { PlayerMenuItems } from "./player-life";
import { PlayerMarks } from "./player-marks";
import { RecentLine } from "./recent-line";
import { useScreen } from "./screen";
import { MINIATURE_MS, sameList, useSlowTable } from "./slow-store";
import { chooseCard, choosePlayer } from "./targeting";
import { viewPlayer } from "./viewing";
import { ZONE_ICONS, ZONE_SLOT } from "./zone-icons";

/** Every how many ms the table is checked for the miniatures during a replay. */
const REPLAY_MS = 30;

/**
 * A card of a miniature. In a replay it **slides** to its new place (also from
 * one zone to another), as on the big board, at the miniature's scale; outside
 * it, it is a plain `span`.
 */
function Sliding({
	card,
	scope,
	spot: positions,
	className,
	...rest
}: {
	card: CardId;
	/** Which scale it is: a miniature's place is no use for another of a different size. */
	scope: string;
	/** Changes when the card changes place. */
	spot: string;
} & ComponentProps<"span">) {
	const ref = useRef<HTMLSpanElement>(null);
	const replaying = useReplay((s) => s.isActive !== null);
	const ms = useSlide();
	const jumps = useReplay((s) => s.jumps);
	const reduceMotion = useNoAnimations();
	useFlip(card, ref, !reduceMotion && (!replaying || ms > 0), `${positions}|${jumps}`, {
		duration: replaying && ms > 0 ? ms : undefined,
		scope: scope,
		noExpiry: replaying,
	});
	return (
		<span
			ref={ref}
			// Tapping is also animated on the other table, as on your own.
			className={cn(!reduceMotion && "transition-[transform] duration-150 ease-out", className)}
			{...rest}
		/>
	);
}

/** Height of a miniature's header (name and life), in px. */
const HEADER = 20;
/** Below this height, the miniature does not paint the battlefield, only the numbers. */
const MIN_HEIGHT_WITH_BATTLEFIELD = 64;
/**
 * From this width and height the other table is painted **at the same scale as
 * your own** (`LargeReading`): in "two boards" each takes half the screen and
 * showing 40 px cards makes no sense.
 */
const LARGE_WIDTH = 420;
const LARGE_HEIGHT = 340;

type MiniData = {
	j: PlayerView | undefined;
	battlefield: CardView[];
	hand: number;
	/**
	 * The hand cards this viewer sees, each in its place: all of a teammate's or of a revealed
	 * hand and, of anyone else's, the ones shown to them. The rest (`null` or beyond), backs.
	 */
	handView: (CardView | null)[];
	library: number;
	/** The top one, if it is face up (revealed). */
	libraryTop: CardView | null;
	/** The top card of each visible zone (the last in the list) and how many there are. */
	graveyard: MiniTop;
	exile: MiniTop;
	command: MiniTop;
	isActive: boolean;
	team: Team | undefined;
};

type MiniTop = { card: CardView | null; n: number };

/**
 * The cards of `player`'s hand that this viewer sees, by their place. A hand that is not open
 * brings no `cards`, but it does say which of them are known (`visible`): the ones shown to
 * everyone or to them are seen from any board.
 */
function seenHand(m: Pick<Table, "zones" | "cards">, player: PlayerId): (CardView | null)[] {
	const hand = m.zones[`${player}:hand`];
	if (hand?.cards) return hand.cards.map((id) => m.cards[id] ?? null);
	const out: (CardView | null)[] = [];
	for (const [i, id] of hand?.visible ?? []) {
		while (out.length < i) out.push(null);
		out[i] = m.cards[id] ?? null;
	}
	return out;
}

/** What `player`'s miniature shows, taken from the table. */
export function miniData(
	m: Pick<Table, "players" | "zones" | "cards" | "general">,
	player: PlayerId,
): MiniData {
	const j = m.players[player];
	const battlefield: CardView[] = [];
	for (const id of cardsIn(m, zoneOf(player, "battlefield"))) {
		const c = m.cards[id];
		if (c) battlefield.push(c);
	}
	const top = (zone: "graveyard" | "exile" | "command"): MiniTop => {
		const ids = cardsIn(m, zoneOf(player, zone));
		const id = ids[ids.length - 1];
		return {
			card: id !== undefined ? (m.cards[id] ?? null) : null,
			n: countIn(m, zoneOf(player, zone)),
		};
	};
	return {
		j,
		battlefield: battlefield,
		graveyard: top("graveyard"),
		exile: top("exile"),
		command: top("command"),
		hand: countIn(m, zoneOf(player, "hand")),
		handView: seenHand(m, player),
		library: countIn(m, zoneOf(player, "library")),
		libraryTop: revealedTopCard(m, player),
		isActive: m.general?.turn.active === player,
		team: j?.team != null ? m.general?.teams.find((e) => e.id === j.team) : undefined,
	};
}

function sameTop(a: MiniTop, b: MiniTop): boolean {
	return a.card === b.card && a.n === b.n;
}

/** Two reads of the same miniature that would paint the same. */
export function sameMiniData(a: MiniData, b: MiniData): boolean {
	return (
		a.j === b.j &&
		a.hand === b.hand &&
		sameList(a.handView, b.handView) &&
		a.library === b.library &&
		a.libraryTop === b.libraryTop &&
		sameTop(a.graveyard, b.graveyard) &&
		sameTop(a.exile, b.exile) &&
		sameTop(a.command, b.command) &&
		a.isActive === b.isActive &&
		a.team === b.team &&
		sameList(a.battlefield, b.battlefield)
	);
}

/**
 * **Another player's board, small**: their name and life, how many cards they
 * have in hand and the library and, underneath, their battlefield to scale.
 * Nothing can be touched: clicking it switches to viewing that player. It is
 * updated at most 10 times per second and without animations, so that 9
 * miniatures do not slow down the big board.
 */
export const MiniBoard = memo(function MiniBoard({
	player,
	w,
	h,
}: {
	player: PlayerId;
	w: number;
	h: number;
}) {
	const { t } = useLang();
	// In a replay the table is checked almost at once: the cards' slide starts with
	// the step, not up to 100 ms later.
	const replaying = useReplay((s) => s.isActive !== null);
	const d = useSlowTable(
		(m) => miniData(m, player),
		sameMiniData,
		replaying ? REPLAY_MS : MINIATURE_MS,
	);
	const online = useNet((s) => s.role !== null);
	const calm = useNoAnimations();
	const pinged = useLive((s) => s.signals.some((x) => x.a === player));
	const originals = useOriginals((s) => s.modes[player]);
	const mode = useScreen((s) => s.mode);
	// How many creatures attack them (them or their cards).
	const attackers = useTable((s) => attackersOf(s.general?.arrows ?? NONE, s.cards, player));
	// With something on the stack and the turn of whom I am viewing, this table can respond.
	const respondable = useTable(
		(s) =>
			!online &&
			!d.isActive &&
			s.me !== null &&
			s.me === s.general?.turn.active &&
			countIn(s, sharedZone("stack")) > 0,
	);
	const j = d.j;
	if (!j) return null;
	const color = d.team?.color ?? j.color;
	const life = d.team?.sharedLife ?? j.life;
	const eliminated = j.eliminated !== null;
	const withBattlefield = h >= MIN_HEIGHT_WITH_BATTLEFIELD;
	const withLine = h >= 110;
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
						// Choosing a target: the arrow goes to this player (attaching asks for a card,
						// and clicking the background does not switch tables halfway through choosing).
						if (mode) {
							choosePlayer(player, t);
							return;
						}
						// Alt + click: a ping ring on the player, on every screen.
						if (e.altKey && online) sendPing(null, player);
						else void viewPlayer(player);
					}}
					aria-label={j.name}
					// Dropping my creatures here attacks this player (`targeting.ts::attackTargetAt`).
					data-attack-player={player}
					className={cn(
						"relative isolate block size-full overflow-hidden rounded-md border-2 bg-black/50 text-left text-white",
						d.isActive && "ring-2 ring-primary",
						fallenClasses(eliminated, calm),
						pinged && "animate-pulse ring-2 ring-primary",
						mode?.kind === "arrow" && "cursor-crosshair ring-2 ring-primary",
					)}
					style={{ borderColor: color }}
				>
					{withBattlefield && j.playmat && tableUrl(j.playmat, 745) && (
						<img
							src={tableUrl(j.playmat, 745) ?? undefined}
							alt=""
							draggable={false}
							className="pointer-events-none absolute inset-0 -z-10 size-full object-cover opacity-70"
						/>
					)}
					<ChatBubble player={player} className="absolute bottom-1 left-1" />
					{respondable && !mode && (
						<span className="pointer-events-none absolute inset-x-0 bottom-1 z-[9500] flex justify-center">
							<span className="flex animate-pulse items-center gap-1 rounded-full bg-primary px-2 py-0.5 text-[10px] font-semibold text-primary-foreground shadow-lg">
								<Icon icon="lucide:reply" className="size-3" />
								{t("Something is on the stack: respond?")}
							</span>
						</span>
					)}
					{withLine && (
						<span
							className="pointer-events-none absolute inset-x-0 z-10 bg-black/45 px-1.5"
							style={{ top: HEADER }}
						>
							<RecentLine player={player} plain />
						</span>
					)}
					<span
						className="absolute inset-x-0 top-0 flex items-center gap-1.5 px-1.5 text-[11px] leading-none"
						style={{ height: HEADER, background: `${color}${d.isActive ? "dd" : "66"}` }}
					>
						{eliminated && <Icon icon="game-icons:death-skull" className="size-3 shrink-0" />}
						{d.isActive && (
							<span
								role="img"
								aria-label={t("Has the turn")}
								className="flex shrink-0 items-center rounded-sm bg-primary p-0.5 text-primary-foreground"
							>
								<Icon icon="lucide:play" className="size-2.5" />
							</span>
						)}
						<span className="min-w-0 flex-1 truncate font-medium">{j.name}</span>
						<PingBadge player={player} />
						{online && <LatencyBadge id={player} />}
						{originals && (
							<Icon icon="lucide:languages" className="size-3 shrink-0 text-white/60" />
						)}
						{attackers > 0 && (
							<span
								className="flex shrink-0 items-center gap-0.5 rounded-sm bg-rose-600 px-1 py-0.5 font-semibold tabular-nums"
								aria-label={t("Attacks on {name}: {count}", {
									name: j.name,
									count: attackers,
								})}
							>
								<Icon icon="game-icons:crossed-swords" className="size-3" />
								{attackers}
							</span>
						)}
						<PlayerMarks player={player} small />
						<span className="flex shrink-0 items-center gap-0.5 tabular-nums">
							<Icon icon="game-icons:hearts" className="size-3" />
							{life}
						</span>
						{w >= 120 && (
							<>
								<span
									className="flex shrink-0 items-center gap-0.5 tabular-nums"
									aria-label={t("Hand")}
								>
									<Icon icon="lucide:hand" className="size-3" />
									{d.hand}
								</span>
								<span
									className="flex shrink-0 items-center gap-0.5 tabular-nums"
									aria-label={t("Library")}
								>
									<Icon icon="game-icons:card-draw" className="size-3" />
									{d.library}
								</span>
							</>
						)}
					</span>
					{withBattlefield && large && <EnlargedCard d={d} w={w} h={h} />}
					{withBattlefield && !large && d.hand > 0 && <MiniHand d={d} w={w} width={width} />}
					{withBattlefield && !large && <MiniZones d={d} w={w} h={h} width={width} />}
					{withBattlefield &&
						!large &&
						d.battlefield.map((c) => {
							if (!c.pos || c.attachedTo !== null || c.groupedUnder !== null) return null;
							// If someone is dragging it, the drag is seen and not its previous place.
							if (isInFlight(useLive.getState(), c.id, () => originOf(c))) return null;
							const p = cardToPx(battlefield, width, c.pos);
							return (
								<Sliding
									key={c.id}
									card={c.id}
									scope="mini"
									spot={`battlefield|${p.x}|${p.y}|${c.tapped}`}
									className="absolute block"
									style={{
										left: p.x - width / 2,
										top: p.y - height / 2,
										width: width,
										height: height,
										zIndex: c.z,
										transform: c.tapped ? "rotate(90deg)" : undefined,
									}}
									{...enlargeHandlers(c.id, false)}
								>
									<CardImage image={visibleFace(c)} width={146} />
									<MiniCue id={c.id} />
								</Sliding>
							);
						})}
					{withBattlefield && (
						<MiniLiveGhosts
							player={player}
							battlefield={battlefield}
							width={width}
							height={height}
						/>
					)}
				</button>
			</ContextMenuTrigger>
			<ContextualContent className="w-64 text-xs">
				<PlayerMenuItems player={player} foreign />
			</ContextualContent>
		</ContextMenu>
	);
});

/** What is seen of a card in a miniature's hand: its face, or the back. */
function HandFace({
	card,
	back: cardBack,
}: {
	card: CardView | null | undefined;
	back: PlayerView["back"] | null;
}) {
	if (card) return <CardImage image={visibleFace(card)} width={146} />;
	return cardBack ? <CardImage image={cardBack} width={146} /> : <GenericCardBack />;
}

/** The transition with which a hand's card back is repositioned in the fan (in a replay). */
function fanTransition(ms: number): string | undefined {
	return ms > 0
		? `left ${ms}ms ease-in-out, top ${ms}ms ease-in-out, transform ${ms}ms ease-in-out`
		: undefined;
}

/** Cap on the backs drawn in a miniature's hand strip. */
const MAX_MINI_HAND = 20;

/**
 * A player's hand, small, at the bottom of their miniature: **always visible**,
 * with the back of that player's deck (the chosen or the generic one) even if
 * the card is double-faced, so that nobody knows what they hold. Only the cards
 * this viewer can really see (a teammate's hand, one shown to everyone) come out
 * face up, in their place; the engine decides those.
 */
function MiniHand({ d, w, width }: { d: MiniData; w: number; width: number }) {
	const n = Math.min(d.hand, MAX_MINI_HAND);
	const cw = Math.max(12, Math.min(width, 30));
	const ch = (cw * 88) / 63;
	const band = ch * 0.62;
	// The same fan as the big hand, to scale: the arc and the rotation shrink with the
	// card size so that it shows without bending it much.
	const scale = ch / 90;
	const pos = fan({ x: 0, y: 0, w: w - 8, h: ch }, n, { w: cw, h: ch }).map((p) => ({
		x: p.x + 4,
		y: ch / 2 + (p.y - ch / 2) * scale,
		turn: p.rotation,
	}));
	const cardBack = d.j?.back ?? null;
	const areOpen = d.handView.length > 0;
	const ms = useSlide();
	return (
		<span
			className="pointer-events-none absolute inset-x-0 bottom-0 z-[9000] block bg-black/55"
			style={{ height: band + 4 }}
			data-hand={areOpen ? "open" : "hidden"}
		>
			{Array.from({ length: n }, (_, i) => {
				// Of the open hand, the visible ones; if any are missing, backs.
				const c = d.handView[i];
				const style = {
					left: (pos[i]?.x ?? 0) - cw / 2,
					top: (pos[i]?.y ?? ch / 2) - ch / 2 + 2,
					width: cw,
					height: ch,
					transform: `rotate(${pos[i]?.turn ?? 0}deg)`,
				};
				const classes = "absolute block overflow-hidden rounded-[2px]";
				// The visible ones carry their id and slide from where they were; the backs only
				// reposition the fan.
				return c ? (
					<Sliding
						key={c.id}
						card={c.id}
						scope="mini"
						spot={`hand|${style.left}|${style.top}`}
						className={cn(classes, "pointer-events-auto")}
						style={style}
						{...enlargeHandlers(c.id, false)}
					>
						<HandFace card={c} back={cardBack} />
					</Sliding>
				) : (
					<span
						key={`r${i}`}
						className={classes}
						style={{ ...style, transition: fanTransition(ms) }}
					>
						<HandFace card={c} back={cardBack} />
					</span>
				);
			})}
		</span>
	);
}

/**
 * A player's zones, small, as on the big board: the command, the library (with
 * its back) and the graveyard and exile with the top card face up (if visible),
 * each with how many it has. In a wide miniature they go in a row at the bottom
 * right, with their name, as on your board; in a narrow one, in a column on the
 * right.
 */
function MiniZones({ d, w, h, width }: { d: MiniData; w: number; h: number; width: number }) {
	const { t } = useLang();
	// While a card slides to a zone, it is not clipped by its frame.
	const sliding = useSlide() > 0;
	const zones: {
		key: ScreenZone;
		name: string;
		card: CardView | null;
		n: number;
		back?: boolean;
	}[] = [];
	if (d.command.n > 0) zones.push({ key: "command", name: t("Command zone"), ...d.command });
	zones.push({
		key: "library",
		name: t("Library"),
		card: d.libraryTop,
		n: d.library,
		back: d.libraryTop === null,
	});
	zones.push({ key: "graveyard", name: t("Graveyard"), ...d.graveyard });
	zones.push({ key: "exile", name: t("Exile"), ...d.exile });
	const inRow = w >= ZONES_ROW;
	const maxHeight = (Math.max(14, Math.min(width * 1.1, 40)) * 88) / 63;
	let th: number;
	if (inRow) {
		th = Math.min(maxHeight, (h - HEADER) * 0.3);
	} else {
		// What remains between the header and the hand strip.
		const handCardWidth = Math.max(12, Math.min(width, 30));
		const band = d.hand > 0 ? ((handCardWidth * 88) / 63) * 0.62 + 4 : 0;
		const room = h - HEADER - band - 6;
		th = Math.min(maxHeight, (room - (zones.length - 1) * 3) / zones.length);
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
				<span key={z.key} className="flex flex-col items-center gap-0.5">
					{withName && (
						// The icon instead of the name: in a narrow miniature or in another language the
						// words of neighboring zones overlapped. The name goes in the `aria-label` below.
						<Icon icon={ZONE_ICONS[z.key]} className="size-2.5 text-white/70" />
					)}
					<span
						className={cn(
							"pointer-events-auto relative block rounded-[2px] border border-white/20 bg-black/50 shadow-[inset_0_1px_3px_rgba(0,0,0,0.5)]",
							!sliding && "overflow-hidden",
						)}
						style={{ width: tw, height: th }}
						aria-label={`${z.name}: ${z.n}`}
						data-zone={z.key}
						{...(z.card ? enlargeHandlers(z.card.id, false) : {})}
					>
						{z.back && z.n > 0 ? (
							d.j?.back ? (
								<CardImage image={d.j.back} width={146} />
							) : (
								<GenericCardBack />
							)
						) : z.card ? (
							<Sliding
								key={z.card.id}
								card={z.card.id}
								scope="mini"
								spot={`zone|${z.key}`}
								className="block size-full"
							>
								<CardImage image={visibleFace(z.card)} width={146} />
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

/** A battlefield card of the big other table, with its effects as on your own board. */
function PlanedCard({ c }: { c: CardView }) {
	const reduceMotion = useNoAnimations();
	const { plane, under, over, above } = useCardPlane(c.id, 244);
	return (
		<span ref={plane} className="absolute inset-0 block">
			<span
				className={cn(
					"absolute inset-0 block",
					!reduceMotion && "transition-[transform] duration-150 ease-out",
				)}
				style={{ transform: c.tapped ? "rotate(90deg)" : undefined }}
			>
				{under}
				<span className="relative block size-full rounded-card shadow-[0_3px_10px_rgba(0,0,0,0.55)]">
					<CardImage image={visibleFace(c)} width={244} name={c.origin?.name} />
					{over}
				</span>
				{above}
			</span>
			<Badges c={c} me={null} />
		</span>
	);
}

/** Does the click come from a finger? */
function isTap(e: React.MouseEvent): boolean {
	return (e.nativeEvent as PointerEvent).pointerType === "touch";
}

/** From this width, a miniature's zones go in a row (as on your board). */
const ZONES_ROW = 400;

/**
 * **The other table, at the scale of your own** (view only): the battlefield
 * with cards the same size as on the big board (`layoutBoard`,
 * `battlefieldSpots`: the same geometry), with their counters and power and
 * toughness, the hand in a fan (always its backs, except what this viewer can
 * see), and the zones with the top card. Clicking it switches to viewing that
 * player.
 */
function EnlargedCard({ d, w, h }: { d: MiniData; w: number; h: number }) {
	const { t } = useLang();
	const sizePercent = useUi((s) => s.table.cardSize);
	const ms = useSlide();
	const height = Math.max(0, h - HEADER);
	const layout = layoutBoard(w, height, sizePercent);
	const cardBack = d.j?.back ?? null;
	const backImage = cardBack ? <CardImage image={cardBack} width={244} /> : <GenericCardBack />;
	const cards: Record<number, CardView> = {};
	for (const c of d.battlefield) cards[c.id] = c;
	const { placed: spots } = battlefieldSpots(
		d.battlefield.map((c) => c.id),
		cards,
		layout,
	);
	// The hand: backs, and face up the ones this viewer really sees.
	const n = Math.min(d.hand, 30);
	const pos = fan(layout.hand, n, layout.smallCard);
	const zones: {
		key: string;
		name: string;
		card: CardView | null;
		n: number;
		back?: boolean;
	}[] = [];
	if (d.command.n > 0) zones.push({ key: "command", name: t("Command zone"), ...d.command });
	zones.push({
		key: "library",
		name: t("Library"),
		card: d.libraryTop,
		n: d.library,
		back: d.libraryTop === null,
	});
	zones.push({ key: "graveyard", name: t("Graveyard"), ...d.graveyard });
	zones.push({ key: "exile", name: t("Exile"), ...d.exile });
	return (
		<div className="pointer-events-none absolute inset-x-0 bottom-0" style={{ top: HEADER }}>
			{d.battlefield.map((c) => {
				const p = spots.get(c.id);
				if (!p) return null;
				if (isInFlight(useLive.getState(), c.id, () => originOf(c))) return null;
				const { w: cw, h: ch } = layout.card;
				return (
					<Sliding
						key={c.id}
						card={c.id}
						scope="enlarge"
						spot={`battlefield|${p.x}|${p.y}`}
						className="pointer-events-auto absolute block"
						style={{
							left: p.x - cw / 2,
							top: p.y - ch / 2,
							width: cw,
							height: ch,
							zIndex: p.z ?? c.z,
						}}
						onClick={(e) => {
							// With an arrow or an attach in progress, the card is the target.
							if (chooseCard(c, t)) e.stopPropagation();
							// With a finger, tapping a card of this big table reads it (does not switch tables).
							else if (isTap(e)) e.stopPropagation();
						}}
						{...enlargeHandlers(c.id)}
					>
						<PlanedCard c={c} />
					</Sliding>
				);
			})}
			{Array.from({ length: n }, (_, i) => {
				const p = pos[i];
				if (!p) return null;
				const visible = d.handView[i];
				const style = {
					left: p.x - layout.smallCard.w / 2,
					top: p.y - layout.smallCard.h / 2,
					width: layout.smallCard.w,
					height: layout.smallCard.h,
					transform: `rotate(${p.rotation}deg)`,
					zIndex: 1000 + i,
				};
				const classes =
					"absolute block overflow-hidden rounded-card shadow-[0_3px_10px_rgba(0,0,0,0.55)]";
				return visible ? (
					<Sliding
						key={visible.id}
						card={visible.id}
						scope="enlarge"
						spot={`hand|${style.left}|${style.top}`}
						className={cn(classes, "pointer-events-auto")}
						style={style}
						// With a finger, tapping it reads it (does not switch tables).
						onClick={(e) => isTap(e) && e.stopPropagation()}
						{...enlargeHandlers(visible.id)}
					>
						<CardImage image={visibleFace(visible)} width={244} />
						{/* On the left: the next card of the fan covers the right. */}
						{visible.revealed && <ShownMark className="bottom-1 left-1" />}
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
				const r = layout.zones[z.key as keyof typeof layout.zones];
				return r ? (
					<span
						key={z.key}
						className="pointer-events-auto absolute flex flex-col items-center"
						style={{ left: r.x, top: r.y - 16, width: r.w, height: r.h + 16 }}
						onClick={(e) => z.card && isTap(e) && e.stopPropagation()}
						{...(z.card ? enlargeHandlers(z.card.id) : {})}
					>
						<span className="h-4 text-[10px] whitespace-nowrap text-white/80">
							{z.name}
							{z.n > 0 ? ` · ${z.n}` : ""}
						</span>
						<span className={cn(ZONE_SLOT, "block", ms === 0 && "overflow-hidden")}>
							{z.back && z.n > 0 ? (
								backImage
							) : z.card ? (
								<Sliding
									key={z.card.id}
									card={z.card.id}
									scope="enlarge"
									spot={`zone|${z.key}`}
									className="block size-full"
								>
									<CardImage image={visibleFace(z.card)} width={244} />
								</Sliding>
							) : null}
						</span>
					</span>
				) : null;
			})}
		</div>
	);
}
