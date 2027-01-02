import type { CardId } from "@/bindings/CardId";
import type { CardView } from "@/bindings/CardView";
import type { PlayerId } from "@/bindings/PlayerId";
import { ASPECT_RATIO, type BoardLayout, type Rect } from "../board-layout";
import { type FieldSpot, hangingCards, PEEK } from "../field-spots";

/**
 * **The geometry of the ghosts' side** (screen only): a band at the top of the board, like whoever
 * sits in front, with a column per ghost; on a phone, a single one (the watched ghost) and, sideways,
 * where there is no height to spare, a column on the left. My battlefield gives it the room: the
 * engine keeps where each of my cards is in fractions of it, so none is moved.
 */

export type GhostColumn = { other: number | null; seat: PlayerId; rect: Rect; cards: Rect };
export type GhostSide = { rect: Rect; columns: GhostColumn[] };

/** Height of a ghost's line: its life and its mana. */
export const GHOST_LINE = 32;
const PADDING = 6;
const GAP = 6;
/** «7 cards in hand», over the end of the battlefield. */
const HAND_LABEL = 14;
/** What the battlefield always keeps. */
const MIN_FIELD = 0.55;

/** The board with the ghosts' side taken from its battlefield (its cards shrink with it). */
export function withGhostSide(
	d: BoardLayout,
	ghosts: readonly { other: number | null; seat: PlayerId }[],
	o: { mobile: boolean; horizontal: boolean; top: number },
): BoardLayout {
	const f = d.battlefield;
	if (ghosts.length === 0 || f.h <= 0 || f.w <= 0) return d;
	const left = o.mobile && o.horizontal;
	const thickness = Math.floor(
		left
			? Math.min(f.w * (1 - MIN_FIELD), Math.max(170, Math.min(260, f.w * 0.3)))
			: Math.min(f.h * (1 - MIN_FIELD) - o.top, Math.max(112, Math.min(190, f.h * 0.22))),
	);
	if (thickness < 80) return d;
	const rect: Rect = left
		? { x: f.x, y: o.top, w: thickness, h: Math.max(0, f.h - o.top - HAND_LABEL) }
		: { x: f.x, y: o.top, w: f.w, h: thickness };
	const battlefield: Rect = left
		? { ...f, x: f.x + thickness, w: f.w - thickness }
		: { ...f, y: o.top + thickness, h: f.h - o.top - thickness };
	const scale = left ? 1 : battlefield.h / f.h;
	const h = Math.round(d.card.h * scale);
	const each = (rect.w - GAP * (ghosts.length - 1)) / ghosts.length;
	const columns = ghosts.map((g, i) => {
		const r: Rect = { x: rect.x + i * (each + GAP), y: rect.y, w: each, h: rect.h };
		return {
			...g,
			rect: r,
			cards: {
				x: r.x + PADDING,
				y: r.y + GHOST_LINE + PADDING,
				w: Math.max(0, r.w - 2 * PADDING),
				h: Math.max(0, r.h - GHOST_LINE - 2 * PADDING),
			},
		};
	});
	return {
		...d,
		battlefield,
		card: { w: Math.round(h * ASPECT_RATIO), h },
		ghosts: { rect, columns },
	};
}

/**
 * Rows of cards inside `r`, as large as they fit without covering each other; if not even a row of
 * the smallest does, they overlap. `tapped`: they lie down, and take their height across.
 */
export function packCards(
	r: Rect,
	tapped: readonly boolean[],
	smallest = 40,
): { h: number; spots: { x: number; y: number }[] } {
	const n = tapped.length;
	if (n === 0 || r.w <= 0 || r.h <= 0) return { h: 0, spots: [] };
	const across = tapped.map((t) => (t ? 1 : ASPECT_RATIO));
	let best = { h: 0, perRow: n };
	for (let rows = 1; rows <= n; rows++) {
		const perRow = Math.ceil(n / rows);
		let h = (r.h - GAP * (rows - 1)) / rows;
		for (let i = 0; i < n; i += perRow) {
			const row = across.slice(i, i + perRow);
			const sum = row.reduce((a, b) => a + b, 0);
			h = Math.min(h, (r.w - GAP * (row.length - 1)) / sum);
		}
		if (h > best.h) best = { h, perRow };
	}
	const overlap = best.h < smallest;
	const h = Math.floor(overlap ? Math.min(smallest, r.h) : best.h);
	const perRow = overlap ? n : best.perRow;
	const rows = Math.ceil(n / perRow);
	const spots: { x: number; y: number }[] = [];
	const top = r.y + (r.h - rows * h - GAP * (rows - 1)) / 2;
	for (let k = 0; k < rows; k++) {
		const row = across.slice(k * perRow, (k + 1) * perRow).map((a) => a * h);
		const sum = row.reduce((a, b) => a + b, 0);
		const last = row[row.length - 1] ?? 0;
		// Overlapped, each one starts a bit after the one before and the last one is whole.
		const squeeze = overlap && sum > r.w ? (r.w - last) / Math.max(1, sum - last) : 1;
		const gap = squeeze < 1 ? 0 : GAP;
		const total = squeeze < 1 ? r.w : sum + gap * (row.length - 1);
		let x = r.x + (r.w - total) / 2;
		for (const w of row) {
			spots.push({ x: x + w / 2, y: top + k * (h + GAP) + h / 2 });
			x += w * squeeze + gap;
		}
	}
	return { h, spots };
}

/** The cards of a ghost, each in its place, with what is attached to them peeking out. */
export function ghostSpots(
	column: GhostColumn,
	ids: readonly CardId[],
	cards: Record<CardId, CardView | undefined>,
): { h: number; spots: Map<CardId, FieldSpot> } {
	const parentOf = (id: CardId) => cards[id]?.attachedTo ?? cards[id]?.groupedUnder ?? null;
	const inside = new Set(ids);
	const loose = ids.filter((id) => {
		const p = parentOf(id);
		return cards[id] && (p === null || !inside.has(p));
	});
	const { h, spots } = packCards(
		column.cards,
		loose.map((id) => cards[id]?.tapped === true),
	);
	const out = new Map<CardId, FieldSpot>();
	const hanging = hangingCards(ids, cards, (id) => inside.has(id));
	loose.forEach((id, i) => {
		const p = spots[i];
		if (!p) return;
		out.set(id, { ...p, z: 10 + i });
		(hanging.get(id) ?? []).forEach((x, k) => {
			const step = PEEK * h * (k + 1);
			out.set(x, { x: p.x - step * ASPECT_RATIO, y: p.y - step, z: Math.max(0, 9 + i - k) });
		});
	});
	return { h, spots: out };
}
