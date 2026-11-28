import { describe, expect, it } from "vitest";
import { fitCorners, guideFrame } from "../viewfinder";

describe("the scanner viewfinder", () => {
	it("the guide frame is a centered card that fits in the box", () => {
		const g = guideFrame(400, 800);
		expect(g.w / g.h).toBeCloseTo(63 / 88);
		expect(g.w).toBeCloseTo(300);
		expect(g.x).toBeCloseTo(50);
		expect(g.y + g.h / 2).toBeCloseTo(400);
		// In landscape the height rules.
		const l = guideFrame(800, 400);
		expect(l.h).toBeCloseTo(300);
		expect(l.x + l.w / 2).toBeCloseTo(400);
	});

	it("fits the frame like the preview, cropping what is left over", () => {
		// A 720 × 1280 frame on a 400 × 800 screen: scale 0.625, 450 × 800, centered (25 px left over
		// on each side).
		const [a, b] = fitCorners(
			[
				{ x: 0, y: 0 },
				{ x: 1, y: 1 },
			],
			720,
			1280,
			{ w: 400, h: 800 },
		);
		expect(a.x).toBeCloseTo(-25);
		expect(a.y).toBeCloseTo(0);
		expect(b.x).toBeCloseTo(425);
		expect(b.y).toBeCloseTo(800);
	});

	it("subtracts where the viewfinder box starts", () => {
		const [p] = fitCorners(
			[{ x: 0.5, y: 0.5 }],
			100,
			100,
			{ w: 200, h: 200 },
			{ left: 0, top: 48 },
		);
		expect(p).toEqual({ x: 100, y: 52 });
	});
});
