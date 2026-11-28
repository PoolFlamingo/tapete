import { describe, expect, it } from "vitest";
import { approach, INTENSITIES_3D, PRESETS_3D, tiltFor } from "../depth";

describe("3D effect of the dragged card", () => {
	it("standing still it does not tilt", () => {
		expect(tiltFor(0, 0)).toEqual({ rx: 0, ry: 0 });
	});

	it("tilts towards where it moves, up to the preset's cap", () => {
		const right = tiltFor(500, 0);
		expect(right.ry).toBeGreaterThan(0);
		expect(right.rx).toBe(0);
		expect(tiltFor(0, -500).rx).toBeGreaterThan(0);
		for (const i of INTENSITIES_3D) {
			const p = PRESETS_3D[i];
			expect(tiltFor(1e6, -1e6, p)).toEqual({ rx: p.tilt, ry: p.tilt });
			expect(tiltFor(-1e6, 1e6, p)).toEqual({ rx: -p.tilt, ry: -p.tilt });
		}
	});

	it("each level is more noticeable than the previous one", () => {
		for (let k = 1; k < INTENSITIES_3D.length; k++) {
			const before = PRESETS_3D[INTENSITIES_3D[k - 1] ?? "medium"];
			const now = PRESETS_3D[INTENSITIES_3D[k] ?? "medium"];
			expect(now.perspective).toBeLessThan(before.perspective);
			expect(now.tilt).toBeGreaterThan(before.tilt);
			expect(now.scale).toBeGreaterThan(before.scale);
			expect(now.shadow).toBeGreaterThan(before.shadow);
			expect(now.hand).toBeGreaterThan(before.hand);
			expect(tiltFor(300, 0, now).ry).toBeGreaterThan(tiltFor(300, 0, before).ry);
		}
	});

	it("the spring reaches its target and stays there", () => {
		let v = 0;
		for (let i = 0; i < 100; i++) v = approach(v, 10);
		expect(v).toBe(10);
		expect(approach(10, 10)).toBe(10);
	});
});
