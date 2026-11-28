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
			expect(tiltFor(1e6, -1e6, p)).toEqual({ rx: p.inclinacion, ry: p.inclinacion });
			expect(tiltFor(-1e6, 1e6, p)).toEqual({ rx: -p.inclinacion, ry: -p.inclinacion });
		}
	});

	it("each level is more noticeable than the previous one", () => {
		for (let k = 1; k < INTENSITIES_3D.length; k++) {
			const before = PRESETS_3D[INTENSITIES_3D[k - 1] ?? "media"];
			const now = PRESETS_3D[INTENSITIES_3D[k] ?? "media"];
			expect(now.perspectiva).toBeLessThan(before.perspectiva);
			expect(now.inclinacion).toBeGreaterThan(before.inclinacion);
			expect(now.escala).toBeGreaterThan(before.escala);
			expect(now.sombra).toBeGreaterThan(before.sombra);
			expect(now.mano).toBeGreaterThan(before.mano);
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
