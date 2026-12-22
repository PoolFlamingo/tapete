/**
 * The geometry of the highlight that slides from one tab to the next
 * (`components/sliding-tabs.tsx`), apart so that it can be tested without a browser.
 */

/** A box relative to its group. */
export type Box = { left: number; top: number; width: number; height: number };

/** The radius of each corner, clockwise from the top left, as CSS lengths. */
export type Corners = readonly [string, string, string, string];

/**
 * The corners of the highlight on its way: of each pair, the roundest all round. In a joined group
 * only the ends are rounded, and a shape round on one side and square on the other looks cut.
 */
export function cornersOnTheWay(a: Corners, b: Corners): Corners {
	const most = Math.max(...[...a, ...b].map((c) => Number.parseFloat(c) || 0));
	const px = `${most}px`;
	return [px, px, px, px];
}

/** The box at a point of the way (0: at the start, 1: at the end). */
export function boxBetween(a: Box, b: Box, progress: number): Box {
	const mix = (x: number, y: number) => x + (y - x) * progress;
	return {
		left: mix(a.left, b.left),
		top: mix(a.top, b.top),
		width: mix(a.width, b.width),
		height: mix(a.height, b.height),
	};
}

/** The `clip-path` that only lets `box` show, inside a group of that size. */
export function clipOf(group: { width: number; height: number }, box: Box, corners: Corners) {
	const px = (n: number) => `${Math.round(n * 100) / 100}px`;
	const right = group.width - box.left - box.width;
	const bottom = group.height - box.top - box.height;
	return `inset(${px(box.top)} ${px(right)} ${px(bottom)} ${px(box.left)} round ${corners.join(" ")})`;
}

/**
 * Whether two tabs are one after another in the same row or column. In a group that wraps, the
 * highlight would cross diagonally over the others: there it changes at once, as always.
 */
export function inLine(a: Box, b: Box): boolean {
	const same = (x: number, y: number) => Math.abs(x - y) <= 1;
	return (
		(same(a.top, b.top) && same(a.height, b.height)) ||
		(same(a.left, b.left) && same(a.width, b.width))
	);
}

/** What is needed of a `MutationRecord` to know which tab was left and which one was chosen. */
export type TabChange<E> = { target: E; before: string | null; now: string | null };

/**
 * The tabs of each group that were left and chosen in the same change. A group without both (the
 * first choice, one that is emptied, several at once) gives nothing: there is no way to go.
 */
export function movesOf<E, G>(
	changes: readonly TabChange<E>[],
	groupOf: (e: E) => G | null,
): { group: G; from: E; to: E }[] {
	const groups = new Map<G, { from: E[]; to: E[] }>();
	for (const c of changes) {
		const [was, is] = [c.before === "true", c.now === "true"];
		if (was === is) continue;
		const group = groupOf(c.target);
		if (group === null) continue;
		const g = groups.get(group) ?? { from: [], to: [] };
		groups.set(group, g);
		(is ? g.to : g.from).push(c.target);
	}
	const out: { group: G; from: E; to: E }[] = [];
	for (const [group, { from, to }] of groups) {
		if (from.length === 1 && to.length === 1) {
			out.push({ group, from: from[0] as E, to: to[0] as E });
		}
	}
	return out;
}
