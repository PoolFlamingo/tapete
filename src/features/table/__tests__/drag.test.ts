import { describe, expect, it } from "vitest";
import { fan, layoutBoard, MAX_POS, posToPx, pxToPos } from "../board-layout";
import { dropDestination } from "../drag";

describe("table geometry", () => {
	it("from pixels to engine position and back, on boards of different sizes", () => {
		for (const [w, h] of [
			[1280, 720],
			[1920, 1080],
			[800, 600],
		]) {
			const d = layoutBoard(w, h);
			for (const p of [
				{ x: 0, y: 0 },
				{ x: 5000, y: 2500 },
				{ x: MAX_POS, y: MAX_POS },
			]) {
				const px = posToPx(d.battlefield, p);
				const rejoin = pxToPos(d.battlefield, px.x, px.y);
				expect(Math.abs(rejoin.x - p.x)).toBeLessThanOrEqual(1);
				expect(Math.abs(rejoin.y - p.y)).toBeLessThanOrEqual(1);
			}
			// Outside the battlefield, it is clamped.
			expect(pxToPos(d.battlefield, -50, -50)).toEqual({ x: 0, y: 0 });
		}
	});

	it("the zones do not overlap and fit on the board", () => {
		const d = layoutBoard(1280, 720, 100, true);
		const rs = Object.values(d.zones);
		for (const r of rs) {
			expect(r.x + r.w).toBeLessThanOrEqual(1280);
			expect(r.y + r.h).toBeLessThanOrEqual(720);
			expect(r.x).toBeGreaterThanOrEqual(d.hand.x + d.hand.w);
		}
		for (let i = 1; i < rs.length; i++) expect(rs[i].x).toBeGreaterThan(rs[i - 1].x + rs[i - 1].w);
	});

	it("the destination depends on where it is dropped", () => {
		const d = layoutBoard(1280, 720);
		const library = d.zones.biblioteca;
		expect(dropDestination(d, library.x + 5, library.y + 5)?.position).toEqual({ type: "top" });
		// Dropping on the bottom half does not hide the card: it still goes on top.
		expect(dropDestination(d, library.x + 5, library.y + library.h - 5)?.position).toEqual({
			type: "top",
		});
		// To the bottom only with Shift.
		expect(dropDestination(d, library.x + 5, library.y + 5, true)?.position).toEqual({
			type: "bottom",
		});
		const graveyard = d.zones.cementerio;
		expect(dropDestination(d, graveyard.x + 2, graveyard.y + 2)?.zone).toEqual({
			type: "owned",
			zone: "graveyard",
		});
		expect(dropDestination(d, d.hand.x + 10, d.hand.y + 10)?.zone).toEqual({
			type: "owned",
			zone: "hand",
		});
		const onBattlefield = dropDestination(d, 640, 200);
		expect(onBattlefield?.zone).toEqual({ type: "owned", zone: "battlefield" });
		expect(onBattlefield?.position.type).toBe("onBattlefield");
		expect(dropDestination(d, 5000, 5000)).toBeNull();
	});

	it("the hand fan fits and does not stick out", () => {
		const d = layoutBoard(1280, 720);
		for (const n of [1, 7, 15, 30]) {
			const a = fan(d.hand, n, d.smallCard);
			expect(a).toHaveLength(n);
			for (const c of a) {
				expect(c.x - d.smallCard.w / 2).toBeGreaterThanOrEqual(d.hand.x - 1);
				expect(c.x + d.smallCard.w / 2).toBeLessThanOrEqual(d.hand.x + d.hand.w + 1);
			}
		}
	});
});
