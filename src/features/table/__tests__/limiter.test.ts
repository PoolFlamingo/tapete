import { describe, expect, it } from "vitest";
import { createLimiter } from "../live/limiter";

describe("limiter for what is sent live", () => {
	it("lets through 20 per second at most", () => {
		let t = 0;
		const passes = createLimiter(50, () => t);
		let n = 0;
		// A pointer that moves every millisecond for one second.
		for (t = 0; t < 1000; t++) if (passes()) n++;
		expect(n).toBe(20);
	});

	it("the first always gets through and so does the forced one", () => {
		let t = 100;
		const passes = createLimiter(100, () => t);
		expect(passes()).toBe(true);
		t = 110;
		expect(passes()).toBe(false);
		expect(passes(true)).toBe(true);
		// And it counts as the last one.
		t = 150;
		expect(passes()).toBe(false);
		t = 215;
		expect(passes()).toBe(true);
	});
});
