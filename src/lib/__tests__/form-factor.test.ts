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
		expect(sizeForWidth(412)).toBe("movil");
		expect(sizeForWidth(639)).toBe("movil");
		expect(sizeForWidth(640)).toBe("tableta");
		expect(sizeForWidth(1023)).toBe("tableta");
		expect(sizeForWidth(1024)).toBe("escritorio");
		expect(sizeForWidth(1280)).toBe("escritorio");
	});
});

describe("formFactorFor", () => {
	it("a computer with a mouse is not touch", () => {
		expect(formFactorFor(base)).toEqual({ size: "escritorio", touch: false, horizontal: true });
	});

	it("Android is touch even if the pointer is not declared coarse", () => {
		const f = formFactorFor({ ...base, width: 412, height: 915, platform: "android" });
		expect(f).toEqual({ size: "movil", touch: true, horizontal: false });
	});

	it("a desktop touch screen is", () => {
		expect(formFactorFor({ ...base, coarsePointer: true }).touch).toBe(true);
	});

	it("rotating the tablet changes landscape and not the size if the width is still tablet", () => {
		const h = formFactorFor({ ...base, width: 1000, height: 800, platform: "android" });
		const v = formFactorFor({ ...base, width: 800, height: 1000, platform: "android" });
		expect(h.horizontal).toBe(true);
		expect(v.horizontal).toBe(false);
		expect(h.size).toBe("tableta");
		expect(v.size).toBe("tableta");
	});

	it("the 1280 dp tablet is desktop in landscape and tablet in portrait", () => {
		expect(formFactorFor({ ...base, width: 1280, height: 800, platform: "android" }).size).toBe(
			"escritorio",
		);
		expect(formFactorFor({ ...base, width: 800, height: 1280, platform: "android" }).size).toBe(
			"tableta",
		);
	});

	it("a phone sideways (914 × 411 dp) is a phone even if wider than 640", () => {
		const f = formFactorFor({ ...base, width: 914, height: 411, platform: "android" });
		expect(f).toEqual({ size: "movil", touch: true, horizontal: true });
		// A tablet is not: its short side is over 600.
		expect(formFactorFor({ ...base, width: 960, height: 600, platform: "android" }).size).toBe(
			"tableta",
		);
		// Nor is a computer with a mouse, however short the window.
		expect(formFactorFor({ ...base, width: 800, height: 500 }).size).toBe("tableta");
	});

	it("forcing the form factor overrides the width and turns on touch", () => {
		const f = formFactorFor({ ...base, forced: "movil" });
		expect(f.size).toBe("movil");
		expect(f.touch).toBe(true);
	});
});

describe("forcedFormFactor", () => {
	it("only accepts movil and tableta", () => {
		expect(forcedFormFactor("movil")).toBe("movil");
		expect(forcedFormFactor("tableta")).toBe("tableta");
		expect(forcedFormFactor("escritorio")).toBeNull();
		expect(forcedFormFactor(undefined)).toBeNull();
	});
});
