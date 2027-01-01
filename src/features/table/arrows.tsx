import { createContext, useContext, useLayoutEffect, useMemo, useRef, useState } from "react";
import type { PlayerId } from "@/bindings/PlayerId";
import { Icon } from "@/components/icon";
import { useLang } from "@/components/language-provider";
import { boardOf, NONE, type Table, useTable } from "@/stores/table-store";
import {
	ARROW_ICONS,
	ARROW_NAMES,
	ARROW_STROKES,
	arrowheadId,
	endpointOwner,
	entryFrom,
} from "./arrow-logic";
import { type BoardLayout, cardToPx } from "./board-layout";
import type { FieldSpot } from "./field-spots";
import { GHOST_ATTRIBUTE } from "./ghost-life";
import { ghostSpots } from "./ghosts/band";
import { fightingGhosts } from "./ghosts/logic";
import { useScreen } from "./screen";

/** A fallback color for an arrow of someone who is no longer there. */
const ARROW_COLOR = "#e11d48";

/**
 * Where each player's table is (its center) as seen from the big board, in its
 * coordinates. `boards.tsx` sets it with several boards; without it (a single
 * board), things from outside come in at the top center.
 */
export const SurroundingBoards = createContext<Partial<Record<PlayerId, { x: number; y: number }>>>(
	{},
);

/**
 * The player whose life counter is on screen: me and, if there is no "me" (the
 * replay with everything visible), the one of the board being viewed.
 */
export function controlsOwner(m: Pick<Table, "me"> & { watching: PlayerId | null }): PlayerId {
	return m.me ?? boardOf(m);
}

/** Attribute of the playing player's life counter (`player-life.tsx`): the arrows aimed at them point there. */
const LIFE_ATTRIBUTE = "data-life-of";

/**
 * **The attack and target arrows** between cards (and towards players), in an
 * SVG over the battlefield. Each one takes the color of whoever placed it, with
 * the **head in the same color** (one marker per color: not every WebKit
 * understands `context-stroke` and it came out black) and, in a multiplayer
 * game, a label with **who it goes to**, in that player's color: this way it is
 * clear who each creature is attacking even if the target is on another table.
 */
export function Arrows({ disp: layout }: { disp: BoardLayout }) {
	const { t } = useLang();
	const arrows = useTable((s) => s.general?.arrows ?? NONE);
	const cards = useTable((s) => s.cards);
	const players = useTable((s) => s.players);
	const viewing = useTable(boardOf);
	// Who I am for the arrows (`controlsOwner`): me or, in a replay with everything
	// visible (without a "me"), the one of the board being viewed.
	const me = useTable(controlsOwner);
	const several = useTable((s) => s.seats.length > 1);
	// The one pointed at in "My arrows": thicker, and the others dim.
	const highlighted = useScreen((s) => s.highlightedArrow);
	const surrounding = useContext(SurroundingBoards);
	const svg = useRef<SVGSVGElement>(null);
	// Where my life counter is (bottom right of the big board): it is measured,
	// because it grows with the counters and the pass turn button.
	const [life, setLife] = useState<{ x: number; y: number } | null>(null);
	// Or that of the board's player, if it is someone else (`BoardControls` shows theirs, not mine).
	const [viewedLife, setViewedLife] = useState<{ x: number; y: number } | null>(null);
	// And the ghost's (top right): the arrows aimed at it arrive there.
	// By the value of its attribute: one per ghost.
	const [ghosts, setGhosts] = useState<Record<string, { x: number; y: number }>>({});
	useLayoutEffect(() => {
		const stage = svg.current?.getBoundingClientRect();
		const measured: Record<string, { x: number; y: number }> = {};
		if (stage) {
			for (const ghostNode of document.querySelectorAll(`[${GHOST_ATTRIBUTE}]`)) {
				const r = ghostNode.getBoundingClientRect();
				// At the bottom edge, in the center; if it is scrolled out of the seat bar, at its edge.
				const list = ghostNode
					.closest("[data-radix-scroll-area-viewport]")
					?.getBoundingClientRect();
				const y = list ? Math.min(Math.max(r.bottom, list.top), list.bottom) : r.bottom;
				measured[ghostNode.getAttribute(GHOST_ATTRIBUTE) ?? ""] = {
					x: r.left + r.width / 2 - stage.left,
					y: y - stage.top + 4,
				};
			}
		}
		setGhosts(measured);
		// At the top edge, in the center: the head does not cover the number.
		const top = (j: PlayerId) => {
			const el = document.querySelector(`[${LIFE_ATTRIBUTE}="${j}"]`);
			if (!stage || !el) return null;
			const r = el.getBoundingClientRect();
			return { x: r.left + r.width / 2 - stage.left, y: r.top - stage.top - 4 };
		};
		setLife(top(me));
		setViewedLife(viewing !== me ? top(viewing) : null);
	}, [me, viewing, layout, arrows]);
	// The ghosts' creatures are on this same board, on their side.
	const zones = useTable((s) => s.zones);
	const general = useTable((s) => s.general);
	const theirs = useMemo(() => {
		const all = new Map<number, FieldSpot>();
		for (const c of layout.ghosts?.columns ?? []) {
			const ids = zones[`${c.seat}:battlefield`]?.cards ?? NONE;
			for (const [id, p] of ghostSpots(c, ids, cards).spots) all.set(id, p);
		}
		return all;
	}, [layout.ghosts, zones, cards]);
	const colors = useMemo(
		() => [...new Set(arrows.map((f) => players[f.ofPlayer]?.color ?? ARROW_COLOR))],
		[arrows, players],
	);
	if (arrows.length === 0) return null;
	// What comes from outside, through the edge of the visible battlefield (with zoom,
	// `battlefield` is the enlarged one and its edges are off screen). Without zoom it is `battlefield`.
	const frame = layout.visible ?? layout.battlefield;
	const start = (j: PlayerId) => {
		const p = entryFrom(frame.w, frame.h, surrounding[j]);
		return { x: frame.x + p.x, y: frame.y + p.y };
	};
	const fighting = fightingGhosts(general);
	const ghostPoint = (key: string) => {
		const f = ghosts[key];
		return f
			? { ...f, here: true }
			: { x: frame.x + frame.w - 80, y: frame.y + Math.min(30, frame.h / 2), here: true };
	};
	/** The point of an end and whether it is on this board (or is my life) or outside. */
	const point = (
		e: (typeof arrows)[number]["from"],
	): { x: number; y: number; here: boolean } | null => {
		if (e.type === "card") {
			const c = cards[e.id];
			if (!c?.pos) return null;
			const onTheirSide = theirs.get(c.id);
			if (onTheirSide) return { x: onTheirSide.x, y: onTheirSide.y, here: true };
			// The creature of a ghost whose side is not shown: where that ghost is.
			const f = fighting.find((g) => g.board.seat === c.controller);
			if (f) return ghostPoint(f.other === null ? "" : String(f.other));
			// A card on someone else's table: the arrow comes in from that table's side.
			if (c.controller === viewing)
				return { ...cardToPx(layout.battlefield, layout.card.w, c.pos), here: true };
			return { ...start(c.controller), here: false };
		}
		// The ghost: its counter (or at the top, where it is placed, if it is hidden).
		if (e.type === "ghost" || e.type === "otherGhost") {
			return ghostPoint(e.type === "ghost" ? "" : String(e.id));
		}
		// Me: my life counter. The one of this board (if I am viewing someone else's): its
		// counter or, without one, top center. Someone else: from their table's side.
		if (e.id === me && life) return { ...life, here: true };
		if (e.id === viewing && viewedLife) return { ...viewedLife, here: true };
		if (e.id === viewing)
			return { x: frame.x + frame.w / 2, y: frame.y + Math.min(30, frame.h / 2), here: true };
		return { ...start(e.id), here: false };
	};
	const drawn = arrows.flatMap((f, i) => {
		const a = point(f.from);
		const b = point(f.to);
		if (!a || !b) return [];
		// Between two tables that are not this one: it shows in their miniatures, not here
		// (and it would be an arrow from an edge to itself).
		if (!a.here && !b.here) return [];
		if (Math.hypot(b.x - a.x, b.y - a.y) < 12) return [];
		const color = players[f.ofPlayer]?.color ?? ARROW_COLOR;
		return [{ f, i, a, b, color }];
	});
	return (
		<>
			<svg
				ref={svg}
				className="pointer-events-none absolute inset-0 size-full"
				style={{ zIndex: 6000 }}
			>
				<defs>
					{colors.map((color) => (
						<marker
							key={color}
							id={arrowheadId(color)}
							viewBox="0 0 10 10"
							refX="8"
							refY="5"
							markerWidth="6"
							markerHeight="6"
							orient="auto-start-reverse"
						>
							<path d="M 0 0 L 10 5 L 0 10 z" fill={color} />
						</marker>
					))}
				</defs>
				{drawn.map(({ f, i, a, b, color }) => (
					<line
						key={i}
						x1={a.x}
						y1={a.y}
						x2={b.x}
						y2={b.y}
						stroke={color}
						strokeWidth={ARROW_STROKES[f.kind].width + (highlighted === i ? 3 : 0)}
						strokeDasharray={ARROW_STROKES[f.kind].dash}
						strokeLinecap={f.kind === "block" ? "round" : undefined}
						markerEnd={`url(#${arrowheadId(color)})`}
						opacity={highlighted === null ? 0.9 : highlighted === i ? 1 : 0.2}
					/>
				))}
			</svg>
			{several &&
				drawn.map(({ f, i, a, b }) => {
					const owner = endpointOwner(f.to, cards);
					const target = owner === null ? undefined : players[owner];
					if (!target) return null;
					const card = f.to.type === "card" ? cards[f.to.id]?.origin?.name : undefined;
					// Near the head, not the middle: that is where you look to see what it reaches.
					const x = a.x + (b.x - a.x) * 0.72;
					const y = a.y + (b.y - a.y) * 0.72;
					const icon = ARROW_ICONS[f.kind];
					return (
						<div
							key={`e${i}`}
							className="pointer-events-none absolute flex max-w-48 items-center gap-1 rounded-full border border-white/40 px-1.5 py-0.5 text-[10px] leading-none font-semibold text-white shadow-md [text-shadow:0_1px_2px_rgba(0,0,0,0.6)]"
							style={{
								left: x,
								top: y,
								transform: "translate(-50%, -50%)",
								background: target.color,
								zIndex: 6001,
							}}
							role="img"
							aria-label={t("{kind} → {name}", {
								kind: t(ARROW_NAMES[f.kind]),
								name: target.name,
							})}
						>
							<Icon icon={icon} className="size-3 shrink-0" />
							<span className="truncate">{card ? `${target.name} · ${card}` : target.name}</span>
						</div>
					);
				})}
		</>
	);
}
