import { describe, expect, it } from "vitest";
import { RING_BUTTON, RING_RADIUS, ringButtons, ringCenter } from "../menus/radial";

const phone = { w: 411, h: 914 };
const side = { w: 914, h: 411 };
const half = RING_BUTTON / 2;

/** Whether every button of the ring is inside the viewport. */
const fits = (finger: { x: number; y: number }, vp: { w: number; h: number }) =>
	ringButtons(ringCenter(finger, vp), 5).every(
		(p) => p.x - half >= 0 && p.x + half <= vp.w && p.y - half >= 0 && p.y + half <= vp.h,
	);

describe("the ring of the long press", () => {
	it("fits whole upright and sideways, touching left, centre, right, top and bottom", () => {
		for (const vp of [phone, side]) {
			for (const x of [4, vp.w / 2, vp.w - 4]) {
				for (const y of [4, vp.h / 2, vp.h - 4]) expect(fits({ x, y }, vp)).toBe(true);
			}
		}
	});
	it("does not move when the finger is far from the edges", () => {
		expect(ringCenter({ x: 200, y: 400 }, phone)).toEqual({ x: 200, y: 400 });
	});
	it("puts the buttons around the centre, the first one on top", () => {
		const c = { x: 100, y: 100 };
		const b = ringButtons(c, 4);
		expect(b[0]?.x).toBeCloseTo(100);
		expect(b[0]?.y).toBeCloseTo(100 - RING_RADIUS);
		expect(b[2]?.y).toBeCloseTo(100 + RING_RADIUS);
	});
});
