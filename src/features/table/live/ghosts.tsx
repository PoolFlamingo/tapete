import { useEffect, useMemo } from "react";
import { useLang } from "@/components/language-provider";
import type { TableWidth } from "@/lib/image-url";
import { type DroppedCard, dropStillHolds, ghostCards, useLive } from "@/stores/live-store";
import { boardOf, useTable } from "@/stores/table-store";
import { useUi } from "@/stores/ui-store";
import { type BoardLayout, cardToPx, posToPx, type Rect } from "../board-layout";
import { CardImage, GenericCardBack, visibleFace } from "../card-image";

/**
 * Removes what has already expired (a still cursor stays 5 s, a dropped card
 * waits 0.8 s for its move to arrive). It goes once on the table, not on each
 * board: the miniatures depend on it too.
 */
export function usePurgeLive() {
	useEffect(() => {
		const i = window.setInterval(() => useLive.getState().purge(performance.now()), 500);
		return () => window.clearInterval(i);
	}, []);
}

/**
 * **What the others move** (E7), over the battlefield being viewed: each
 * player's cursor with their color and name, the card they drag (if it is not
 * visible to me, its back) and the ping rings. It moves with a 100 ms
 * transition: the data arrives at 10–20 per second and this way it looks smooth.
 * It receives no clicks (`pointer-events-none`).
 */
export function LiveGhosts({ disp: layout }: { disp: BoardLayout }) {
	const { t } = useLang();
	const active = useUi((s) => s.table.liveMovement);
	const viewing = useTable(boardOf);
	// The store's records are selected (same reference while they do not change) and
	// the list is derived apart: not even `useShallow` fixes a selector that returns new
	// tuples on each read, and React loops (#185).
	const liveGhosts = useLive((s) => s.ghosts);
	const liveDropped = useLive((s) => s.dropped);
	const ghosts = useMemo(() => Object.entries(liveGhosts), [liveGhosts]);
	const dropped = useMemo(
		() => Object.entries(liveDropped).filter(([, x]) => x.where?.board === viewing),
		[liveDropped, viewing],
	);
	const pings = useLive((s) => s.signals);
	const players = useTable((s) => s.players);
	const cards = useTable((s) => s.cards);
	const reduceMotion = useUi((s) => s.table.reduceMotion);

	if (!active) return null;
	const transition = reduceMotion ? undefined : "transform 100ms linear";
	return (
		<div className="pointer-events-none absolute inset-0 overflow-hidden" style={{ zIndex: 8500 }}>
			{pings.map((s) => {
				const c = s.card === null ? undefined : cards[s.card];
				if (
					!c?.pos ||
					c.zone.type !== "owned" ||
					c.zone.zone !== "battlefield" ||
					c.zone.player !== viewing
				) {
					return null;
				}
				const p = cardToPx(layout.battlefield, layout.card.w, c.pos);
				const color = players[s.player]?.color ?? "#e11d48";
				return (
					<div
						key={s.id}
						className="absolute animate-ping rounded-xl border-4"
						style={{
							left: p.x - layout.card.w * 0.7,
							top: p.y - layout.card.h * 0.6,
							width: layout.card.w * 1.4,
							height: layout.card.h * 1.2,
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
					battlefield={layout.battlefield}
					w={layout.card.w}
					h={layout.card.h}
				/>
			))}
			{ghosts.map(([key, f]) => {
				const player = Number(key);
				if (f.board !== viewing) return null;
				const p = posToPx(layout.battlefield, f);
				const color = players[player]?.color ?? "#e11d48";
				const name = players[player]?.name ?? t("Player");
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
								w={layout.card.w}
								h={layout.card.h}
								// Stacked: the first one, below the pointer.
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

/** A card someone else holds, centered on their pointer (its back if not visible to me). */
function FlyingCard({
	id,
	w,
	h,
	dx,
	dy,
	width = 244,
}: {
	id: number;
	w: number;
	h: number;
	dx: number;
	dy: number;
	width?: TableWidth;
}) {
	const card = useTable((s) => s.cards[id]);
	return (
		<div
			className="absolute opacity-80 shadow-xl"
			style={{
				width: w,
				height: h,
				left: -w / 2 + dx,
				top: -h / 2 + dy,
				transform: card?.tapped ? "rotate(90deg)" : undefined,
			}}
		>
			{card ? <CardImage image={visibleFace(card)} width={width} /> : <GenericCardBack />}
		</div>
	);
}

/**
 * **What the others move, over the miniature** of a board: their cursors and the
 * cards they drag across it (small), the same as on the big one. `battlefield` is the
 * rectangle of the battlefield within the miniature.
 */
export function MiniLiveGhosts({
	player,
	battlefield,
	width,
	height,
}: {
	player: number;
	battlefield: Rect;
	width: number;
	height: number;
}) {
	const { t } = useLang();
	const active = useUi((s) => s.table.liveMovement);
	const liveGhosts = useLive((s) => s.ghosts);
	const liveDropped = useLive((s) => s.dropped);
	const ghosts = useMemo(
		() => Object.entries(liveGhosts).filter(([, f]) => f.board === player),
		[liveGhosts, player],
	);
	const dropped = useMemo(
		() => Object.entries(liveDropped).filter(([, x]) => x.where?.board === player),
		[liveDropped, player],
	);
	const players = useTable((s) => s.players);
	const reduceMotion = useUi((s) => s.table.reduceMotion);
	if (!active || (ghosts.length === 0 && dropped.length === 0)) return null;
	const transition = reduceMotion ? undefined : "transform 100ms linear";
	return (
		<div className="pointer-events-none absolute inset-0" style={{ zIndex: 8500 }}>
			{dropped.map(([id, x]) => (
				<DroppedCardView
					key={id}
					id={Number(id)}
					s={x}
					battlefield={battlefield}
					w={width}
					h={height}
					width={146}
				/>
			))}
			{ghosts.map(([key, f]) => {
				const p = posToPx(battlefield, f);
				const color = players[Number(key)]?.color ?? "#e11d48";
				const name = players[Number(key)]?.name ?? t("Player");
				return (
					<div
						key={key}
						className="absolute top-0 left-0 will-change-transform"
						style={{ transform: `translate(${p.x}px, ${p.y}px)`, transition: transition }}
					>
						{ghostCards(f).map((id, i) => (
							<FlyingCard key={id} id={id} w={width} h={height} dx={i * 3} dy={i * 2} width={146} />
						))}
						{/* As on the big board: small, a dot without a name could not be seen. */}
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
 * A card someone else has just dropped: it keeps being painted where they
 * dropped it until its move arrives (its previous place is not seen), so that it
 * neither disappears for a moment nor slides from there.
 */
function DroppedCardView({
	id,
	s,
	battlefield,
	w,
	h,
	width,
}: {
	id: number;
	s: DroppedCard;
	battlefield: Rect;
	w: number;
	h: number;
	width?: TableWidth;
}) {
	const card = useTable((m) => m.cards[id]);
	if (!card || !s.where || !dropStillHolds(s, card)) return null;
	const p = cardToPx(battlefield, w, s.where);
	return (
		<div className="absolute top-0 left-0" style={{ transform: `translate(${p.x}px, ${p.y}px)` }}>
			<FlyingCard id={id} w={w} h={h} dx={0} dy={0} width={width} />
		</div>
	);
}
