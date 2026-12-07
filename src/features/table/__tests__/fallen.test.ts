import { describe, expect, it } from "vitest";
import { fallenClasses } from "../fallen";

describe("fallenClasses", () => {
	it("a fallen player is gray; the others carry no filter", () => {
		expect(fallenClasses(true, false)).toContain("grayscale(1)");
		expect(fallenClasses(false, false)).not.toContain("grayscale");
	});
	it("the transition only with animations on", () => {
		expect(fallenClasses(true, false)).toContain("duration-[600ms]");
		expect(fallenClasses(true, true)).not.toContain("duration");
		expect(fallenClasses(true, true)).toContain("grayscale(1)");
	});
});
