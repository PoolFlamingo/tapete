import { describe, expect, it } from "vitest";
import { forcedFormFactor, formFactorFor, sizeForWidth } from "@/lib/form-factor";

const base = {
	width: 1440,
	height: 900,
	coarsePointer: false,
	platform: "desktop" as const,
	forced: null,
};

describe("sizeForWidth", () => {
	it("breaks at 640 and 1024", () => {
		expect(sizeForWidth(412)).toBe("phone");
		expect(sizeForWidth(639)).toBe("phone");
		expect(sizeForWidth(640)).toBe("tablet");
		expect(sizeForWidth(1023)).toBe("tablet");
		expect(sizeForWidth(1024)).toBe("desktop");
		expect(sizeForWidth(1280)).toBe("desktop");
	});
});

describe("formFactorFor", () => {
	it("a computer with a mouse is not touch", () => {
		expect(formFactorFor(base)).toEqual({ size: "desktop", touch: false, horizontal: true });
	});

	it("Android is touch even if the pointer is not declared coarse", () => {
		const f = formFactorFor({ ...base, width: 412, height: 915, platform: "android" });
		expect(f).toEqual({ size: "phone", touch: true, horizontal: false });
	});

	it("a desktop touch screen is", () => {
		expect(formFactorFor({ ...base, coarsePointer: true }).touch).toBe(true);
	});

	it("rotating the tablet changes landscape and not the size if the width is still tablet", () => {
		const h = formFactorFor({ ...base, width: 1000, height: 800, platform: "android" });
		const v = formFactorFor({ ...base, width: 800, height: 1000, platform: "android" });
		expect(h.horizontal).toBe(true);
		expect(v.horizontal).toBe(false);
		expect(h.size).toBe("tablet");
		expect(v.size).toBe("tablet");
	});

	it("the 1280 dp tablet is desktop in landscape and tablet in portrait", () => {
		expect(formFactorFor({ ...base, width: 1280, height: 800, platform: "android" }).size).toBe(
			"desktop",
		);
		expect(formFactorFor({ ...base, width: 800, height: 1280, platform: "android" }).size).toBe(
			"tablet",
		);
	});

	it("a phone sideways (914 × 411 dp) is a phone even if wider than 640", () => {
		const f = formFactorFor({ ...base, width: 914, height: 411, platform: "android" });
		expect(f).toEqual({ size: "phone", touch: true, horizontal: true });
		// A tablet is not: its short side is over 600.
		expect(formFactorFor({ ...base, width: 960, height: 600, platform: "android" }).size).toBe(
			"tablet",
		);
		// Nor is a computer with a mouse, however short the window.
		expect(formFactorFor({ ...base, width: 800, height: 500 }).size).toBe("tablet");
	});

	it("forcing the form factor overrides the width and turns on touch", () => {
		const f = formFactorFor({ ...base, forced: "phone" });
		expect(f.size).toBe("phone");
		expect(f.touch).toBe(true);
	});
});

describe("forcedFormFactor", () => {
	it("only accepts phone and tablet", () => {
		expect(forcedFormFactor("phone")).toBe("phone");
		expect(forcedFormFactor("tablet")).toBe("tablet");
		expect(forcedFormFactor("desktop")).toBeNull();
		expect(forcedFormFactor(undefined)).toBeNull();
	});
});
