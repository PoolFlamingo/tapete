import { createContext, useContext, useLayoutEffect, useMemo, useRef, useState } from "react";
import type { PlayerId } from "@/bindings/PlayerId";
import { Icon } from "@/components/icon";
import { useLang } from "@/components/language-provider";
import { boardOf, NONE, type Table, useTable } from "@/stores/table-store";
import { arrowheadId, endpointOwner, entryFrom } from "./arrow-logic";
import { type BoardLayout, posToPx } from "./board-layout";
import { GHOST_ATTRIBUTE } from "./ghost-life";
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
export function controlsOwner(m: Pick<Table, "yo"> & { mirando: PlayerId | null }): PlayerId {
	return m.yo ?? boardOf(m);
}

/** Attribute of the playing player's life counter (`player-life.tsx`): the arrows aimed at them point there. */
const LIFE_ATTRIBUTE = "data-vida-de";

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
	const arrows = useTable((s) => s.general?.flechas ?? NONE);
	const cards = useTable((s) => s.cartas);
	const players = useTable((s) => s.jugadores);
	const viewing = useTable(boardOf);
	// Who I am for the arrows (`controlsOwner`): me or, in a replay with everything
	// visible (without a "me"), the one of the board being viewed.
	const me = useTable(controlsOwner);
	const several = useTable((s) => s.asientos.length > 1);
	// The one pointed at in "My arrows": thicker, and the others dim.
	const highlighted = useScreen((s) => s.flechaResaltada);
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
				// At the bottom edge, in the center.
				measured[ghostNode.getAttribute(GHOST_ATTRIBUTE) ?? ""] = {
					x: r.left + r.width / 2 - stage.left,
					y: r.bottom - stage.top + 4,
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
	const colors = useMemo(
		() => [...new Set(arrows.map((f) => players[f.deJugador]?.color ?? ARROW_COLOR))],
		[arrows, players],
	);
	if (arrows.length === 0) return null;
	// What comes from outside, through the edge of the visible battlefield (with zoom,
	// `campo` is the enlarged one and its edges are off screen). Without zoom it is `campo`.
	const frame = layout.visible ?? layout.campo;
	const start = (j: PlayerId) => {
		const p = entryFrom(frame.w, frame.h, surrounding[j]);
		return { x: frame.x + p.x, y: frame.y + p.y };
	};
	/** The point of an end and whether it is on this board (or is my life) or outside. */
	const point = (
		e: (typeof arrows)[number]["de"],
	): { x: number; y: number; aqui: boolean } | null => {
		if (e.tipo === "carta") {
			const c = cards[e.id];
			if (!c?.pos) return null;
			// A card on someone else's table: the arrow comes in from that table's side.
			if (c.controlador === viewing) return { ...posToPx(layout.campo, c.pos), aqui: true };
			return { ...start(c.controlador), aqui: false };
		}
		// The ghost: its counter (or at the top, where it is placed, if it is hidden).
		if (e.tipo === "fantasma" || e.tipo === "otroFantasma") {
			const f = ghosts[e.tipo === "fantasma" ? "" : String(e.id)];
			return f
				? { ...f, aqui: true }
				: { x: frame.x + frame.w - 80, y: frame.y + Math.min(30, frame.h / 2), aqui: true };
		}
		// Me: my life counter. The one of this board (if I am viewing someone else's): its
		// counter or, without one, top center. Someone else: from their table's side.
		if (e.id === me && life) return { ...life, aqui: true };
		if (e.id === viewing && viewedLife) return { ...viewedLife, aqui: true };
		if (e.id === viewing)
			return { x: frame.x + frame.w / 2, y: frame.y + Math.min(30, frame.h / 2), aqui: true };
		return { ...start(e.id), aqui: false };
	};
	const drawn = arrows.flatMap((f, i) => {
		const a = point(f.de);
		const b = point(f.a);
		if (!a || !b) return [];
		// Between two tables that are not this one: it shows in their miniatures, not here
		// (and it would be an arrow from an edge to itself).
		if (!a.aqui && !b.aqui) return [];
		if (Math.hypot(b.x - a.x, b.y - a.y) < 12) return [];
		const color = players[f.deJugador]?.color ?? ARROW_COLOR;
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
						strokeWidth={(f.tipo === "ataque" ? 4 : 2.5) + (highlighted === i ? 3 : 0)}
						strokeDasharray={f.tipo === "objetivo" ? "8 5" : undefined}
						markerEnd={`url(#${arrowheadId(color)})`}
						opacity={highlighted === null ? 0.9 : highlighted === i ? 1 : 0.2}
					/>
				))}
			</svg>
			{several &&
				drawn.map(({ f, i, a, b }) => {
					const owner = endpointOwner(f.a, cards);
					const target = owner === null ? undefined : players[owner];
					if (!target) return null;
					const card = f.a.tipo === "carta" ? cards[f.a.id]?.origen?.nombre : undefined;
					// Near the head, not the middle: that is where you look to see what it reaches.
					const x = a.x + (b.x - a.x) * 0.72;
					const y = a.y + (b.y - a.y) * 0.72;
					const icon = f.tipo === "ataque" ? "game-icons:crossed-swords" : "game-icons:on-target";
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
							aria-label={t("{tipo} → {nombre}", {
								tipo: f.tipo === "ataque" ? t("Attack") : t("Target"),
								nombre: target.nombre,
							})}
						>
							<Icon icon={icon} className="size-3 shrink-0" />
							<span className="truncate">
								{card ? `${target.nombre} · ${card}` : target.nombre}
							</span>
						</div>
					);
				})}
		</>
	);
}
