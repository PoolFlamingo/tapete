import { describe, expect, it } from "vitest";
import { distance, midpoint, pinchZoom, scrollAfterZoom } from "../zoom-gestures";

describe("distance and midpoint", () => {
	it("the distance between two fingers", () => {
		expect(distance({ x: 0, y: 0 }, { x: 3, y: 4 })).toBe(5);
	});

	it("the midpoint", () => {
		expect(midpoint({ x: 0, y: 10 }, { x: 10, y: 30 })).toEqual({ x: 5, y: 20 });
	});
});

describe("pinchZoom", () => {
	it("moving the fingers twice as far apart doubles the zoom", () => {
		expect(pinchZoom(0.8, 100, 200)).toBe(1.6);
	});

	it("pinching them reduces it", () => {
		expect(pinchZoom(1, 200, 100)).toBe(0.5);
	});

	it("does not go past the limits", () => {
		expect(pinchZoom(1, 100, 1000, 0.4, 2.5)).toBe(2.5);
		expect(pinchZoom(1, 100, 1, 0.4, 2.5)).toBe(0.4);
	});

	it("without a starting distance there is no change", () => {
		expect(pinchZoom(0.8, 0, 50)).toBe(0.8);
	});

	it("comes out with two decimals, like setZoom", () => {
		expect(pinchZoom(1, 300, 301)).toBe(1);
		expect(pinchZoom(1, 100, 123)).toBe(1.23);
	});
});

describe("scrollAfterZoom", () => {
	it("at twice the zoom, what was under the fingers is still there", () => {
		// A content point at y = 300 + 100 = 400; on doubling it is at 800.
		expect(scrollAfterZoom(300, 100, 1, 2)).toBe(700);
		expect(700 + 100).toBe(800);
	});

	it("without a zoom change, the scroll does not move", () => {
		expect(scrollAfterZoom(123, 45, 0.8, 0.8)).toBe(123);
	});
});
