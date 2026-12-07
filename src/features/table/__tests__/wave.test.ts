import { describe, expect, it } from "vitest";
import { untappedIn } from "../effects";
import { waveDelays } from "../wave";

describe("waveDelays", () => {
	it("goes from left to right, 30 ms per place", () => {
		expect(
			waveDelays([
				{ id: 1, x: 300 },
				{ id: 2, x: 100 },
				{ id: 3, x: 200 },
			]),
		).toEqual({ 2: 0, 3: 30, 1: 60 });
	});
	it("never goes past 400 ms", () => {
		const many = Array.from({ length: 30 }, (_, i) => ({ id: i, x: i }));
		const d = waveDelays(many);
		expect(Math.max(...Object.values(d))).toBe(400);
		expect(d[29]).toBe(400);
	});
	it("8 tapped cards are untapped in under half a second", () => {
		const d = waveDelays(Array.from({ length: 8 }, (_, i) => ({ id: i, x: i * 10 })));
		expect(Math.max(...Object.values(d)) + 150).toBeLessThan(500);
	});
});

describe("untappedIn", () => {
	it("only what was tapped and now is not", () => {
		const before = { 1: { tapped: true }, 2: { tapped: false }, 3: { tapped: true } };
		const patch = [
			{ id: 1, tapped: false },
			{ id: 2, tapped: false },
			{ id: 3, tapped: true },
			{ id: 4, tapped: false },
		];
		expect(untappedIn(before, patch)).toEqual([1]);
	});
});
