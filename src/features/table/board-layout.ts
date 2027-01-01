/**
 * **Geometry of the table on screen.** Given the size of the board, where each
 * zone goes (battlefield, hand, library, graveyard…). It is screen-only: where
 * each card is on the battlefield is stored by the engine (`Pos`, 0–10,000) and
 * here it is only converted to pixels.
 *
 * `distribute` (Phase G) arranges several boards on the screen; `layoutBoard`
 * arranges the zones inside one.
 */

import type { GhostSide } from "./ghosts/band";

export type Rect = { x: number; y: number; w: number; h: number };

/** Aspect ratio of a card (63 × 88 mm). */
export const ASPECT_RATIO = 63 / 88;
/** The furthest an engine position reaches on each axis. */
export const MAX_POS = 10_000;

/** There is no sideboard at the table (Pablo, 2026-12-09): what is played is the list. */
export type ScreenZone = "library" | "graveyard" | "exile" | "command";

export type BoardLayout = {
	board: Rect;
	/**
	 * Where engine positions are converted to pixels. Without zoom it is the
	 * battlefield area; with it (`gestures.ts::withView`) it is the enlarged
	 * battlefield.
	 */
	battlefield: Rect;
	/** With zoom, the area of the battlefield that is actually visible. */
	visible?: Rect;
	hand: Rect;
	zones: Record<ScreenZone, Rect>;
	/** Size of a battlefield card (untapped). */
	card: { w: number; h: number };
	/** Size of a card in the hand and in the zones. */
	smallCard: { w: number; h: number };
	/** Solo, with ghosts that fight: their side, above my battlefield (`ghosts/band.ts`). */
	ghosts?: GhostSide;
};

/**
 * Lays out the board: the battlefield on top; at the bottom, the hand on the
 * left and the zones on the right. `size` is the one from Settings > Table
 * (25–200 %). `left` is what the open seat bar covers on mobile: the battlefield
 * starts after it, because the engine places cards from the left and the first
 * ones of each row ended up under the bar, where they cannot be touched.
 */
export function layoutBoard(
	w: number,
	h: number,
	sizePercent = 100,
	mobile = false,
	left = 0,
): BoardLayout {
	const scale = Math.max(0.25, Math.min(2, sizePercent / 100));
	// The bottom strip: 22 % of the height, between 90 and 220 px.
	let band = Math.round(Math.max(90, Math.min(220, h * 0.22)));
	const zoneCount = 4;
	const gap = 8;
	let ch = band - 26;
	let cw = Math.round(ch * ASPECT_RATIO);
	// On a phone in portrait (~390 wide) the zones at the strip's height took up more
	// than the screen and the hand was left without room: there the zones (and the
	// small cards) shrink until they leave the hand half the width.
	if (mobile && zoneCount * (cw + gap) + gap > w * 0.5) {
		cw = Math.max(20, Math.floor((w * 0.5 - gap) / zoneCount - gap));
		ch = Math.round(cw / ASPECT_RATIO);
		// And the strip gets lower with them: what is left over is for the battlefield.
		band = Math.max(90, ch + 26);
	}
	const x0 = Math.max(0, Math.min(left, w / 2));
	const battlefield: Rect = { x: x0, y: 0, w: w - x0, h: Math.max(0, h - band) };
	const zonesWidth = zoneCount * (cw + gap) + gap;
	const zonesY = h - band + 8;
	const names: ScreenZone[] = ["command", "library", "graveyard", "exile"];
	const zones = {} as Record<ScreenZone, Rect>;
	names.forEach((n, i) => {
		zones[n] = { x: w - zonesWidth + gap + i * (cw + gap), y: zonesY, w: cw, h: ch };
	});
	const hand: Rect = { x: 8, y: h - band, w: Math.max(0, w - zonesWidth - 16), h: band };
	// On the battlefield, the card looks somewhat bigger than in the strip.
	const fh = Math.round(Math.min(battlefield.h * 0.24, 240) * scale);
	return {
		board: { x: 0, y: 0, w, h },
		battlefield: battlefield,
		hand: hand,
		zones: zones,
		card: { w: Math.round(fh * ASPECT_RATIO), h: fh },
		smallCard: { w: cw, h: ch },
	};
}

/** The center in pixels of an engine position within the battlefield. */
export function posToPx(battlefield: Rect, p: { x: number; y: number }): { x: number; y: number } {
	return {
		x: battlefield.x + (p.x / MAX_POS) * battlefield.w,
		y: battlefield.y + (p.y / MAX_POS) * battlefield.h,
	};
}

/**
 * The center in pixels of a **card** on the battlefield: as `posToPx`, but whole from side to side.
 * The engine puts what it places by itself at 6 % of the width, thinking of a wide screen, and on a
 * phone, where a card takes up a fifth, the first one of each row was left half outside.
 */
export function cardToPx(
	battlefield: Rect,
	cardWidth: number,
	p: { x: number; y: number },
): { x: number; y: number } {
	const c = posToPx(battlefield, p);
	const half = Math.min(cardWidth, battlefield.w) / 2;
	const end = battlefield.x + battlefield.w - half;
	return { x: Math.max(battlefield.x + half, Math.min(end, c.x)), y: c.y };
}

/** The engine position of a point of the battlefield (clamped to the battlefield). */
export function pxToPos(battlefield: Rect, x: number, y: number): { x: number; y: number } {
	const rx = battlefield.w > 0 ? (x - battlefield.x) / battlefield.w : 0;
	const ry = battlefield.h > 0 ? (y - battlefield.y) / battlefield.h : 0;
	const clamp = (v: number) => Math.round(Math.max(0, Math.min(1, v)) * MAX_POS);
	return { x: clamp(rx), y: clamp(ry) };
}

/** Is the point inside the rectangle? */
export function isInside(r: Rect, x: number, y: number): boolean {
	return x >= r.x && x <= r.x + r.w && y >= r.y && y <= r.y + r.h;
}

/**
 * The positions of the hand cards in a fan: each one's center and its rotation.
 * If they do not fit, they overlap.
 */
export function fan(
	hand: Rect,
	n: number,
	card: { w: number; h: number },
): { x: number; y: number; rotation: number }[] {
	if (n === 0) return [];
	const step = n > 1 ? Math.min(card.w * 0.92, (hand.w - card.w) / (n - 1)) : 0;
	const total = step * (n - 1) + card.w;
	const x0 = hand.x + (hand.w - total) / 2 + card.w / 2;
	const middle = (n - 1) / 2;
	return Array.from({ length: n }, (_, i) => {
		const d = n > 1 ? (i - middle) / Math.max(middle, 1) : 0;
		return {
			x: x0 + i * step,
			y: hand.y + hand.h / 2 + Math.abs(d) * 6,
			rotation: d * Math.min(8, n),
		};
	});
}

// ── Several boards (Phase G) ──────────────────────────────────────────────

/**
 * How the boards are arranged:
 * - `single`: one is visible and the player chips switch boards.
 * - `split`: two boards, side by side or one above the other.
 * - `focus`: one big and the others as miniatures in a strip.
 * - `grid`: all the same size.
 * - `teams`: a grid with teammates together.
 * - `mobile`: one board at a time, that of the seat being viewed, and the others
 *   are not painted (not even miniatures); you switch from the seat bar. It is
 *   neither chosen nor remembered: on a phone it is forced (`useBoardLayout`).
 */
export type BoardLayoutMode = "single" | "split" | "focus" | "grid" | "teams" | "mobile";

export type StripSide = "top" | "right" | "bottom";

export type BoardLayoutConfig = {
	mode: BoardLayoutMode;
	/** Where the miniature strip goes in `focus`. */
	strip: StripSide;
	/** In `split`, the share the first one gets (0.2–0.8). */
	ratio: number;
	/** In `split`, side by side (vertical) or one above the other. */
	vertical: boolean;
};

/** The layout forced on mobile: it does not depend on the settings or on how many play. */
export const MOBILE_BOARD_LAYOUT: BoardLayoutConfig = {
	mode: "mobile",
	strip: "bottom",
	ratio: 0.7,
	vertical: true,
};

export const FACTORY_BOARD_LAYOUT: BoardLayoutConfig = {
	mode: "single",
	strip: "bottom",
	ratio: 0.7,
	vertical: true,
};

/** The modes that make sense with `n` boards (and the teams one, only if there are teams). */
export function modesFor(n: number, withTeams = false): BoardLayoutMode[] {
	if (n <= 1) return ["single"];
	if (n === 2) return ["single", "split", "focus", "grid"];
	return withTeams ? ["single", "focus", "grid", "teams"] : ["single", "focus", "grid"];
}

/** Gap between boards, in pixels. */
export const GAP = 4;
/** The smallest share left to one side of `dividido`. */
export const MIN_RATIO = 0.2;
export const MAX_RATIO = 0.8;

export function clampRatio(p: number): number {
	return Math.max(MIN_RATIO, Math.min(MAX_RATIO, p));
}

/** Splits `total` pixels into `n` pieces separated by `GAP`, without overshooting or overlapping. */
function slices(total: number, n: number): { start: number; length: number }[] {
	const free = Math.max(0, total - GAP * (n - 1));
	const base = Math.floor(free / n);
	return Array.from({ length: n }, (_, i) => ({ start: i * (base + GAP), length: base }));
}

/** The grid of `n` cells inside `r`: the one that leaves the cells biggest. */
function gridRects(n: number, r: Rect): Rect[] {
	let best = { cols: 1, area: -1 };
	for (let cols = 1; cols <= n; cols++) {
		const rows = Math.ceil(n / cols);
		const w = (r.w - GAP * (cols - 1)) / cols;
		const h = (r.h - GAP * (rows - 1)) / rows;
		const area = Math.max(0, w) * Math.max(0, h);
		if (area > best.area) best = { cols, area };
	}
	const cols = best.cols;
	const rows = Math.ceil(n / cols);
	const xs = slices(r.w, cols);
	const ys = slices(r.h, rows);
	const cells: Rect[] = [];
	for (let i = 0; i < n; i++) {
		const row = Math.floor(i / cols);
		const inRow = row === rows - 1 ? n - row * cols : cols;
		// The last row, if not full, is centered.
		const shift = Math.floor(((cols - inRow) * (xs[0].length + GAP)) / 2);
		const x = xs[i % cols];
		const y = ys[row];
		cells.push({
			x: r.x + x.start + (row === rows - 1 ? shift : 0),
			y: r.y + y.start,
			w: x.length,
			h: y.length,
		});
	}
	return cells;
}

/**
 * Arranges `n` boards in `r`. The result has one rectangle per board, in the
 * same order (0 is your own). `large` is the board shown big in `focus` (by
 * default, your own); `teams`, the team of each board (`null`: no team) for the
 * `teams` mode.
 *
 * It is only screen geometry: they never overlap or leave `r`.
 */
export function distribute(
	n: number,
	r: Rect,
	c: BoardLayoutConfig,
	large = 0,
	teams: (number | null)[] = [],
): Rect[] {
	if (n <= 0) return [];
	if (c.mode === "mobile") return distributeMobile(n, r, large);
	if (n === 1 || c.mode === "single") return [r, ...Array.from({ length: n - 1 }, () => EMPTY)];
	const mode = c.mode === "split" && n !== 2 ? "grid" : c.mode;
	switch (mode) {
		case "split": {
			const p = clampRatio(c.ratio);
			if (c.vertical) {
				const free = r.w - GAP;
				const a = Math.floor(free * p);
				return [
					{ x: r.x, y: r.y, w: a, h: r.h },
					{ x: r.x + a + GAP, y: r.y, w: free - a, h: r.h },
				];
			}
			const free = r.h - GAP;
			const a = Math.floor(free * p);
			return [
				{ x: r.x, y: r.y, w: r.w, h: a },
				{ x: r.x, y: r.y + a + GAP, w: r.w, h: free - a },
			];
		}
		case "focus": {
			const g = Math.max(0, Math.min(n - 1, large));
			const others = Array.from({ length: n }, (_, i) => i).filter((i) => i !== g);
			const output: Rect[] = new Array(n);
			const horizontal = c.strip === "top" || c.strip === "bottom";
			const side = horizontal ? r.h : r.w;
			// The strip never takes more than 40 % of the screen.
			const thickness = Math.floor(
				Math.min(
					side * 0.4,
					horizontal
						? Math.max(60, Math.min(160, r.h * 0.22))
						: Math.max(100, Math.min(280, r.w * 0.22)),
				),
			);
			let body: Rect;
			let strip: Rect;
			if (c.strip === "top") {
				strip = { x: r.x, y: r.y, w: r.w, h: thickness };
				body = { x: r.x, y: r.y + thickness + GAP, w: r.w, h: r.h - thickness - GAP };
			} else if (c.strip === "bottom") {
				body = { x: r.x, y: r.y, w: r.w, h: r.h - thickness - GAP };
				strip = { x: r.x, y: r.y + body.h + GAP, w: r.w, h: thickness };
			} else {
				body = { x: r.x, y: r.y, w: r.w - thickness - GAP, h: r.h };
				strip = { x: r.x + body.w + GAP, y: r.y, w: thickness, h: r.h };
			}
			output[g] = body;
			const parts = slices(horizontal ? strip.w : strip.h, others.length);
			others.forEach((i, k) => {
				output[i] = horizontal
					? { x: strip.x + parts[k].start, y: strip.y, w: parts[k].length, h: strip.h }
					: { x: strip.x, y: strip.y + parts[k].start, w: strip.w, h: parts[k].length };
			});
			return output;
		}
		case "teams": {
			// Teammates together: first your own team and then the others by team; those
			// without a team go at the end, each in its own order.
			const mine = teams[0] ?? null;
			// Your own first; then your teammates; then the other teams by number; at the
			// end, those without a team, each in its own order.
			const key = (i: number): number => {
				if (i === 0) return -1e9;
				const e = teams[i] ?? null;
				if (e === null) return 1e6 + i;
				return e === mine ? -1e6 + i : e * 100 + i;
			};
			const order = Array.from({ length: n }, (_, i) => i).sort((a, b) => key(a) - key(b) || a - b);
			const cells = gridRects(n, r);
			const output: Rect[] = new Array(n);
			order.forEach((board, k) => {
				output[board] = cells[k];
			});
			return output;
		}
		default:
			return gridRects(n, r);
	}
}

/**
 * The mobile mode: the `large` board (the one being viewed) takes the whole
 * screen and the others have no area, so they are not painted. It never leaves
 * `r`.
 */
export function distributeMobile(n: number, r: Rect, large: number): Rect[] {
	const g = Math.max(0, Math.min(n - 1, large));
	return Array.from({ length: n }, (_, i) => (i === g ? r : EMPTY));
}

/** A rectangle without area, for the boards that are not visible. */
export const EMPTY: Rect = { x: 0, y: 0, w: 0, h: 0 };

/** The layout a game of `n` players starts with. */
export function defaultBoardLayout(n: number, spectator = false): BoardLayoutConfig {
	// Whoever is only watching has no board of their own: to begin with, all the same size.
	if (spectator && n >= 2) return { ...FACTORY_BOARD_LAYOUT, mode: "grid" };
	return { ...FACTORY_BOARD_LAYOUT, mode: n <= 1 ? "single" : n === 2 ? "split" : "focus" };
}

/**
 * Where the layout for `n` players is remembered: the spectator's is kept apart
 * (negative) from the player's.
 */
export const boardLayoutKey = (n: number, spectator: boolean) => (spectator ? -n : n);

/** The one that applies for `n` players: the saved one if usable, otherwise the factory one. */
export function boardLayoutFor(
	saved: Record<number, BoardLayoutConfig> | undefined,
	n: number,
	withTeams = false,
	spectator = false,
): BoardLayoutConfig {
	const g = saved?.[boardLayoutKey(n, spectator)];
	if (!g || !modesFor(n, withTeams).includes(g.mode)) return defaultBoardLayout(n, spectator);
	return { ...FACTORY_BOARD_LAYOUT, ...g, ratio: clampRatio(g.ratio) };
}

/**
 * The order in which boards are arranged. Over the network, your own first and
 * the others by seat starting from it; in a local multiplayer game, the seats
 * as they are, so that the boards do not jump when switching players.
 */
export function boardOrder(seats: number[], me: number | null, local: boolean): number[] {
	const i = me === null ? -1 : seats.indexOf(me);
	if (local || i <= 0) return [...seats];
	return [...seats.slice(i), ...seats.slice(0, i)];
}

/** The ratio corresponding to a pointer at `(x, y)` when dragging the `dividido` separator. */
export function ratioFromPointer(r: Rect, x: number, y: number, vertical: boolean): number {
	const length = (vertical ? r.w : r.h) - GAP;
	if (length <= 0) return FACTORY_BOARD_LAYOUT.ratio;
	return clampRatio(((vertical ? x - r.x : y - r.y) - GAP / 2) / length);
}
