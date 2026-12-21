import { describe, expect, it } from "vitest";
import {
	type BoardLayoutConfig,
	boardLayoutFor,
	boardOrder,
	clampRatio,
	defaultBoardLayout,
	distribute,
	EMPTY,
	FACTORY_BOARD_LAYOUT,
	GAP,
	layoutBoard,
	MOBILE_BOARD_LAYOUT,
	modesFor,
	type Rect,
	ratioFromPointer,
} from "../board-layout";

const SCREEN: Rect = { x: 10, y: 20, w: 1280, h: 720 };

const config = (part: Partial<BoardLayoutConfig>): BoardLayoutConfig => ({
	...FACTORY_BOARD_LAYOUT,
	...part,
});

function overlap(a: Rect, b: Rect): boolean {
	return a.x < b.x + b.w && b.x < a.x + a.w && a.y < b.y + b.h && b.y < a.y + a.h;
}

function isInside(a: Rect, r: Rect): boolean {
	return a.x >= r.x && a.y >= r.y && a.x + a.w <= r.x + r.w && a.y + a.h <= r.y + r.h;
}

/** The visible rectangles (the "single" ones have the others empty). */
const visibleItems = (rs: Rect[]) => rs.filter((r) => r.w > 0 && r.h > 0);

describe("distribute", () => {
	it("returns nothing without boards", () => {
		expect(distribute(0, SCREEN, config({ mode: "grid" }))).toEqual([]);
	});

	it("with one board it takes everything", () => {
		expect(distribute(1, SCREEN, config({ mode: "grid" }))).toEqual([SCREEN]);
	});

	it("«single» leaves your own whole and the others with no area", () => {
		const rs = distribute(4, SCREEN, config({ mode: "single" }));
		expect(rs).toHaveLength(4);
		expect(rs[0]).toEqual(SCREEN);
		expect(rs.slice(1)).toEqual([EMPTY, EMPTY, EMPTY]);
	});

	for (const mode of ["split", "focus", "grid", "teams"] as const) {
		for (let n = 2; n <= 10; n++) {
			it(`${mode} with ${n} boards: inside the screen and without overlapping`, () => {
				const teams = Array.from({ length: n }, (_, i) => (i % 3 === 0 ? null : i % 2));
				for (const strip of ["top", "right", "bottom"] as const) {
					for (const vertical of [true, false]) {
						const rs = distribute(
							n,
							SCREEN,
							config({ mode: mode, strip: strip, vertical }),
							n - 1,
							teams,
						);
						expect(rs).toHaveLength(n);
						const vis = visibleItems(rs);
						// "split" with more than two falls back to grid: all of them are visible.
						expect(vis).toHaveLength(n);
						for (const r of vis) {
							expect(Number.isInteger(r.x) || Number.isFinite(r.x)).toBe(true);
							expect(isInside(r, SCREEN)).toBe(true);
						}
						for (let i = 0; i < vis.length; i++) {
							for (let j = i + 1; j < vis.length; j++) {
								expect(overlap(vis[i], vis[j])).toBe(false);
							}
						}
					}
				}
			});
		}
	}

	it("«split» divides according to the ratio, with the gap between the two", () => {
		const [a, b] = distribute(2, SCREEN, config({ mode: "split", ratio: 0.75, vertical: true }));
		expect(a.h).toBe(SCREEN.h);
		expect(b.x).toBe(a.x + a.w + GAP);
		expect(a.w + GAP + b.w).toBe(SCREEN.w);
		expect(a.w).toBeGreaterThan(b.w);
	});

	it("horizontal «split» puts one above the other", () => {
		const [a, b] = distribute(2, SCREEN, config({ mode: "split", ratio: 0.5, vertical: false }));
		expect(a.w).toBe(SCREEN.w);
		expect(b.y).toBe(a.y + a.h + GAP);
		expect(a.h + GAP + b.h).toBe(SCREEN.h);
	});

	it("«split» limits the ratio so that neither disappears", () => {
		expect(clampRatio(0)).toBe(0.2);
		expect(clampRatio(1)).toBe(0.8);
		const [a, b] = distribute(2, SCREEN, config({ mode: "split", ratio: 0, vertical: true }));
		expect(a.w).toBeGreaterThan(100);
		expect(b.w).toBeGreaterThan(a.w);
	});

	it("«focus» gives the big board to the chosen one and a strip to the rest", () => {
		const rs = distribute(4, SCREEN, config({ mode: "focus", strip: "bottom" }), 2);
		const large = rs[2];
		for (const [i, r] of rs.entries()) {
			if (i === 2) continue;
			expect(large.w * large.h).toBeGreaterThan(r.w * r.h);
			expect(r.y).toBeGreaterThan(large.y + large.h - 1);
		}
	});

	it("«focus» with the strip on the right leaves the big one on the left", () => {
		const rs = distribute(3, SCREEN, config({ mode: "focus", strip: "right" }), 0);
		expect(rs[0].x).toBe(SCREEN.x);
		expect(rs[1].x).toBeGreaterThan(rs[0].x + rs[0].w - 1);
		expect(rs[1].x).toBe(rs[2].x);
	});

	it("«focus» with the big one out of range uses the last one", () => {
		const rs = distribute(3, SCREEN, config({ mode: "focus" }), 99);
		expect(rs[2].w).toBeGreaterThan(rs[0].w);
	});

	it("«grid» of 4 makes 2×2 on a landscape screen", () => {
		const rs = distribute(4, SCREEN, config({ mode: "grid" }));
		expect(new Set(rs.map((r) => r.x)).size).toBe(2);
		expect(new Set(rs.map((r) => r.y)).size).toBe(2);
	});

	it("«grid» centers the last row if it is not full", () => {
		const rs = distribute(3, SCREEN, config({ mode: "grid" }));
		// With 3 there is a row of 2 and one of 1, or three in a row: either way, symmetrical.
		const row = rs.filter((r) => r.y === rs[2].y);
		if (row.length === 1) {
			const left = rs[2].x - SCREEN.x;
			const right = SCREEN.x + SCREEN.w - (rs[2].x + rs[2].w);
			expect(Math.abs(left - right)).toBeLessThanOrEqual(1);
		}
	});

	it("«teams» puts your teammates together", () => {
		// Boards 0 and 3 belong to team 0; 1 and 2, to team 1.
		const rs = distribute(4, SCREEN, config({ mode: "teams" }), 0, [0, 1, 1, 0]);
		const cell = (r: Rect) => `${r.x},${r.y}`;
		const order = [0, 3, 1, 2].map((i) => cell(rs[i]));
		// The cells follow the reading order of the grid.
		const readingOrder = [...rs].sort((a, b) => a.y - b.y || a.x - b.x).map(cell);
		expect(readingOrder).toEqual(order);
	});

	it("«teams» leaves those without a team at the end", () => {
		const rs = distribute(3, SCREEN, config({ mode: "teams" }), 0, [null, null, 0]);
		const readingOrder = [...rs.keys()].sort((a, b) => rs[a].y - rs[b].y || rs[a].x - rs[b].x);
		expect(readingOrder[0]).toBe(0);
	});

	it("copes with a tiny screen without negative sizes", () => {
		for (const mode of ["split", "focus", "grid", "teams"] as const) {
			const rs = distribute(10, { x: 0, y: 0, w: 30, h: 20 }, config({ mode: mode }));
			for (const r of rs) {
				expect(r.w).toBeGreaterThanOrEqual(0);
				expect(r.h).toBeGreaterThanOrEqual(0);
			}
		}
	});
});

describe("the mobile mode", () => {
	// A phone in landscape: 914 × 411 dp (minus the top bar).
	const MOBILE: Rect = { x: 0, y: 52, w: 914, h: 359 };

	for (let n = 1; n <= 10; n++) {
		it(`with ${n} players: always one board, the chosen one, and nothing goes off screen`, () => {
			for (let chosen = 0; chosen < n; chosen++) {
				const rs = distribute(n, MOBILE, MOBILE_BOARD_LAYOUT, chosen);
				expect(rs).toHaveLength(n);
				expect(visibleItems(rs)).toEqual([MOBILE]);
				expect(rs[chosen]).toEqual(MOBILE);
				for (const r of rs) expect(isInside(r, MOBILE) || r === EMPTY).toBe(true);
			}
		});
	}

	it("a chosen one out of range uses the last one; with nobody, nothing", () => {
		expect(distribute(3, MOBILE, MOBILE_BOARD_LAYOUT, 9)[2]).toEqual(MOBILE);
		expect(distribute(3, MOBILE, MOBILE_BOARD_LAYOUT, -4)[0]).toEqual(MOBILE);
		expect(distribute(0, MOBILE, MOBILE_BOARD_LAYOUT)).toEqual([]);
	});

	it("it does not need choosing: it is not among the modes for any number of players", () => {
		for (let n = 1; n <= 10; n++) expect(modesFor(n, true)).not.toContain("mobile");
	});

	it("does not change the desktop and tablet modes", () => {
		const rs = distribute(3, SCREEN, config({ mode: "grid" }));
		expect(visibleItems(rs)).toHaveLength(3);
	});
});

describe("modesFor", () => {
	it("with only one there is nothing to choose", () => {
		expect(modesFor(1)).toEqual(["single"]);
	});
	it("«split» only with two", () => {
		expect(modesFor(2)).toContain("split");
		expect(modesFor(3)).not.toContain("split");
	});
	it("«teams» from three and only if there are teams", () => {
		expect(modesFor(2, true)).not.toContain("teams");
		expect(modesFor(4)).not.toContain("teams");
		expect(modesFor(4, true)).toContain("teams");
	});
});

describe("size requirements", () => {
	const hd: Rect = { x: 0, y: 0, w: 1280, h: 720 };
	for (const mode of ["focus", "grid", "teams"] as const) {
		for (let n = 2; n <= 10; n++) {
			it(`${mode} with ${n}: all of them measure at least 40 × 28`, () => {
				for (const r of distribute(n, hd, config({ mode: mode }))) {
					expect(r.w).toBeGreaterThanOrEqual(40);
					expect(r.h).toBeGreaterThanOrEqual(28);
				}
			});
		}
	}
	for (let n = 2; n <= 10; n++) {
		it(`focus with ${n}: the big one is the largest`, () => {
			const rs = distribute(n, hd, config({ mode: "focus" }), 0);
			for (const r of rs.slice(1)) expect(rs[0].w * rs[0].h).toBeGreaterThan(r.w * r.h);
		});
	}
});

describe("boardLayoutFor", () => {
	it("by default: split with 2 and focus with more", () => {
		expect(defaultBoardLayout(1).mode).toBe("single");
		expect(defaultBoardLayout(2).mode).toBe("split");
		expect(defaultBoardLayout(6).mode).toBe("focus");
		// Someone only watching sees all boards the same size (and a single one does not change).
		expect(defaultBoardLayout(2, true).mode).toBe("grid");
		expect(defaultBoardLayout(4, true).mode).toBe("grid");
		expect(defaultBoardLayout(1, true).mode).toBe("single");
	});
	it("the spectator's one is saved separately from the player's", () => {
		const g = { 4: config({ mode: "teams" }), [-4]: config({ mode: "focus" }) };
		expect(boardLayoutFor(g, 4, true, true).mode).toBe("focus");
		expect(boardLayoutFor(g, 4, true, false).mode).toBe("teams");
		expect(boardLayoutFor({ 4: config({ mode: "focus" }) }, 4, false, true).mode).toBe("grid");
	});
	it("uses the saved one and clamps its ratio", () => {
		const g = { 2: config({ mode: "focus", ratio: 5 }) };
		const d = boardLayoutFor(g, 2);
		expect(d.mode).toBe("focus");
		expect(d.ratio).toBe(0.8);
	});
	it("discards a saved one that is no use for that number", () => {
		expect(boardLayoutFor({ 3: config({ mode: "split" }) }, 3).mode).toBe("focus");
		expect(boardLayoutFor(undefined, 4).mode).toBe("focus");
	});
	it("a saved «teams» without teams goes back to the factory one", () => {
		const g = { 4: config({ mode: "teams" }) };
		expect(boardLayoutFor(g, 4, false).mode).toBe("focus");
		expect(boardLayoutFor(g, 4, true).mode).toBe("teams");
	});
});

describe("boardOrder", () => {
	it("in a local game leaves the seats as they are", () => {
		expect(boardOrder([0, 1, 2, 3], 2, true)).toEqual([0, 1, 2, 3]);
	});
	it("over the network starts with your own and continues by seat", () => {
		expect(boardOrder([0, 1, 2, 3], 2, false)).toEqual([2, 3, 0, 1]);
	});
	it("whoever is watching (without a seat) sees the seat order", () => {
		expect(boardOrder([0, 1, 2], null, false)).toEqual([0, 1, 2]);
		expect(boardOrder([0, 1, 2], 9, false)).toEqual([0, 1, 2]);
	});
});

describe("ratioFromPointer", () => {
	const r: Rect = { x: 100, y: 0, w: 1004, h: 600 };
	it("the pointer in the middle gives one half", () => {
		expect(ratioFromPointer(r, 100 + 502, 0, true)).toBeCloseTo(0.5, 2);
	});
	it("matches what distribute() hands out", () => {
		const c = config({ mode: "split", vertical: true, ratio: 0.3 });
		const [a] = distribute(2, r, c);
		const p = ratioFromPointer(r, a.x + a.w + GAP / 2, 0, true);
		expect(p).toBeCloseTo(0.3, 2);
	});
	it("does not go past the limits", () => {
		expect(ratioFromPointer(r, -500, 0, true)).toBe(0.2);
		expect(ratioFromPointer(r, 9999, 0, true)).toBe(0.8);
		expect(ratioFromPointer(r, 0, 9999, false)).toBe(0.8);
	});
});

describe("layoutBoard on a phone in portrait", () => {
	it("the zones leave the hand half the width and the bottom strip", () => {
		const d = layoutBoard(392, 800, 100, true);
		const left = Math.min(
			...Object.values(d.zones)
				.filter((z) => z.w > 0)
				.map((z) => z.x),
		);
		expect(left).toBeGreaterThanOrEqual(392 * 0.5 - 1);
		expect(d.hand.w).toBeGreaterThan(150);
		expect(d.battlefield.h).toBeGreaterThan(800 - 120);
	});
	it("without `mobile` (or with room) nothing changes", () => {
		expect(layoutBoard(392, 800, 100, false)).toEqual(layoutBoard(392, 800));
		expect(layoutBoard(1400, 900, 100, true)).toEqual(layoutBoard(1400, 900, 100));
		expect(layoutBoard(873, 392, 100, true)).toEqual(layoutBoard(873, 392));
	});
});

describe("the battlefield beside the seat bar", () => {
	it("starts where the bar ends and leaves the hand and the zones where they were", () => {
		const free = layoutBoard(866, 412, 100, true);
		const beside = layoutBoard(866, 412, 100, true, 116);
		expect(free.battlefield.x).toBe(0);
		expect(beside.battlefield).toEqual({ ...free.battlefield, x: 116, w: 750 });
		expect(beside.hand).toEqual(free.hand);
		expect(beside.zones).toEqual(free.zones);
	});

	it("never takes more than half the board", () => {
		expect(layoutBoard(200, 400, 100, true, 180).battlefield).toMatchObject({ x: 100, w: 100 });
	});
});
