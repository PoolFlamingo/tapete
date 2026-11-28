import type { DeviceSize } from "@/lib/form-factor";

/**
 * How the library is laid out according to the screen (mobile plan, M3.2). All pure: the column
 * calculations are tested without a screen.
 */

export type TileSize = "s" | "m" | "l";

/** The columns of the usual grid (desktop and tablet). */
const COLUMNS: Record<TileSize, string> = {
	s: "grid-cols-[repeat(auto-fill,minmax(140px,1fr))]",
	m: "grid-cols-[repeat(auto-fill,minmax(180px,1fr))]",
	l: "grid-cols-[repeat(auto-fill,minmax(240px,1fr))]",
};

/**
 * The classes of the tile grid. On mobile, two columns (one below 360 px wide) whatever the chosen
 * size: the size is not chosen with a finger. With the phone in landscape (600 px or more) more
 * fit: tiles of about 170 px, so that you do not get two huge covers that do not fit in height.
 * Elsewhere, as always.
 */
export function gridClasses(size: DeviceSize, card: TileSize): string {
	return size === "phone"
		? "grid-cols-1 gap-2.5 min-[360px]:grid-cols-2 min-[600px]:grid-cols-[repeat(auto-fill,minmax(170px,1fr))]"
		: `${COLUMNS[card]} gap-4`;
}

// ── The list ─────────────────────────────────────────────────────────────

export interface ListColumn {
	id: string;
	/** Width in px (the name: the minimum; it takes whatever is left over). */
	px: number;
	/** If not everything fits, the lowest-numbered ones are removed first. */
	remove?: number;
	/** The ones that stay on mobile, if they fit. */
	mobile?: boolean;
}

export interface ListOptions {
	/** There is a checkbox to select. */
	checkboxes: boolean;
	mobile: boolean;
	/** With a finger, the “⋯” button takes more room. */
	touch: boolean;
}

const CHECKBOX_WIDTH = 28;
const COVER_WIDTH = 40;
const MENU = 32;
const TOUCH_MENU = 56;
const GAP = 12;
const ROW_PADDING = 16 + 2;
/** The name on mobile shrinks down to this before columns are removed. */
const MIN_MOBILE_NAME = 120;

/**
 * The columns that fit in `width`: removes the expendable ones (those with the lowest `remove`
 * first) until they fit. On mobile, only the name and those marked `mobile`, and if even those do
 * not fit, only the name.
 */
export function columnsThatFit<C extends ListColumn>(all: C[], width: number, o: ListOptions): C[] {
	const menu = o.touch ? TOUCH_MENU : MENU;
	const measure = (c: C[]) =>
		COVER_WIDTH +
		menu +
		(o.checkboxes ? CHECKBOX_WIDTH : 0) +
		ROW_PADDING +
		c.reduce((a, x) => a + (o.mobile && x.id === "name" ? MIN_MOBILE_NAME : x.px), 0) +
		GAP * (c.length + 2);
	if (o.mobile) {
		const few = all.filter((c) => c.mobile || c.id === "name");
		return measure(few) <= width ? few : all.filter((c) => c.id === "name");
	}
	let cols = all;
	const turn = all.filter((c) => c.remove).sort((a, b) => (a.remove ?? 0) - (b.remove ?? 0));
	for (const c of turn) {
		if (measure(cols) <= width) break;
		cols = cols.filter((x) => x !== c);
	}
	return cols;
}

/** The `grid-template-columns` of the header and of each row. */
export function listTemplate(cols: ListColumn[], o: ListOptions): string {
	const name = (c: ListColumn) => (o.mobile ? "minmax(0,1fr)" : `minmax(${c.px}px,1fr)`);
	return `${o.checkboxes ? "28px " : ""}40px ${cols
		.map((c) => (c.id === "name" ? name(c) : `${c.px}px`))
		.join(" ")} ${o.touch ? `${TOUCH_MENU}px` : `${MENU}px`}`;
}
