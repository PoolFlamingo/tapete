import { describe, expect, it } from "vitest";
import { approach, glintFor, INTENSITIES_3D, PRESETS_3D, tiltFor, trailFor } from "../depth";

describe("3D effect of the dragged card", () => {
	it("standing still it neither tilts nor leaves its shadow behind", () => {
		expect(tiltFor(0, 0)).toEqual({ rx: 0, ry: 0 });
		expect(trailFor(0, 0)).toEqual({ sx: 0, sy: 0 });
		expect(glintFor(0)).toBe(0);
	});

	it("tilts towards where it moves, a few degrees at most", () => {
		const right = tiltFor(500, 0);
		expect(right.ry).toBeGreaterThan(0);
		expect(right.rx).toBe(0);
		expect(tiltFor(0, -500).rx).toBeGreaterThan(0);
		for (const i of INTENSITIES_3D) {
			const p = PRESETS_3D[i];
			expect(tiltFor(1e6, -1e6, p)).toEqual({ rx: p.tilt, ry: p.tilt });
			expect(tiltFor(-1e6, 1e6, p)).toEqual({ rx: -p.tilt, ry: -p.tilt });
			// Just enough to read as 3D (Pablo, 2026-12-06): never the 16–32° of the first version.
			expect(p.tilt).toBeLessThanOrEqual(10);
			expect(p.handTilt).toBeLessThanOrEqual(10);
			expect(p.perspective).toBeGreaterThanOrEqual(1000);
		}
	});

	it("the shadow stays behind the movement, up to the preset's cap", () => {
		const right = trailFor(500, 0);
		expect(right.sx).toBeLessThan(0);
		expect(right.sy).toBe(0);
		expect(trailFor(0, -500).sy).toBeGreaterThan(0);
		for (const i of INTENSITIES_3D) {
			const p = PRESETS_3D[i];
			expect(trailFor(1e6, -1e6, p)).toEqual({ sx: -p.trailMax, sy: p.trailMax });
		}
	});

	it("the glint follows the turn and stays on the card", () => {
		const p = PRESETS_3D.medium;
		expect(glintFor(p.tilt, p)).toBe(-1);
		expect(glintFor(-p.tilt, p)).toBe(1);
		expect(glintFor(100, p)).toBe(-1);
	});

	it("each level is more noticeable than the previous one", () => {
		for (let k = 1; k < INTENSITIES_3D.length; k++) {
			const before = PRESETS_3D[INTENSITIES_3D[k - 1] ?? "medium"];
			const now = PRESETS_3D[INTENSITIES_3D[k] ?? "medium"];
			expect(now.perspective).toBeLessThan(before.perspective);
			expect(now.tilt).toBeGreaterThan(before.tilt);
			expect(now.height).toBeGreaterThan(before.height);
			expect(now.scale).toBeGreaterThan(before.scale);
			expect(now.shadow).toBeGreaterThan(before.shadow);
			expect(now.trailMax).toBeGreaterThan(before.trailMax);
			expect(now.glint).toBeGreaterThan(before.glint);
			expect(now.hand).toBeGreaterThan(before.hand);
			expect(now.handTilt).toBeGreaterThan(before.handTilt);
		}
	});

	it("the spring reaches its target and stays there", () => {
		let v = 0;
		for (let i = 0; i < 100; i++) v = approach(v, 10);
		expect(v).toBe(10);
		expect(approach(10, 10)).toBe(10);
	});
});
