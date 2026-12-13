import { describe, expect, it } from "vitest";
import { reaches, vignetteMask, vignetteStops, WHOLE } from "../playmat-look";

describe("the radius of the veil and the blur", () => {
	it("at 100 % covers everything, without a mask", () => {
		expect(vignetteStops(WHOLE)).toBeNull();
		expect(vignetteStops(140)).toBeNull();
		expect(vignetteMask(WHOLE)).toEqual({});
	});
	it("just below 100 % is almost the same as covering everything", () => {
		const [, opaque] = vignetteStops(99) ?? [0, 0];
		expect(opaque).toBeLessThan(2);
	});
	it("at 0 % the clear part reaches the corners: nothing is painted", () => {
		expect(vignetteStops(0)?.[0]).toBe(100);
		expect(reaches(0)).toBe(false);
		expect(reaches(1)).toBe(true);
	});
	it("a smaller radius leaves more of the centre clear", () => {
		const [a] = vignetteStops(30) ?? [0];
		const [b] = vignetteStops(70) ?? [0];
		expect(a).toBeGreaterThan(b);
	});
	it("the mask goes from clear in the centre to opaque at the edges", () => {
		const m = vignetteMask(50);
		expect(m.maskImage).toMatch(
			/^radial-gradient\(ellipse farthest-corner at center, transparent [\d.]+%, black [\d.]+%\)$/,
		);
		expect(m.WebkitMaskImage).toBe(m.maskImage);
	});
});
