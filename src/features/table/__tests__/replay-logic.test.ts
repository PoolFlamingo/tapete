import { describe, expect, it } from "vitest";
import type { Milestone } from "@/bindings/Milestone";
import {
	MAX_WAIT_MS,
	MIN_WAIT_MS,
	moveDuration,
	newEvents,
	nextMilestone,
	pauseBetween,
	previousMilestone,
} from "../replay-logic";

const milestone = (pos: number): Milestone => ({ pos, turno: pos, ronda: 1, activo: 0, tMs: 0 });
const milestones = [milestone(4), milestone(10), milestone(17)];

describe("previousMilestone and nextMilestone", () => {
	it("the previous one is the start of the turn before, or the beginning", () => {
		expect(previousMilestone(milestones, 12)).toBe(10);
		expect(previousMilestone(milestones, 10)).toBe(4);
		expect(previousMilestone(milestones, 4)).toBe(0);
		expect(previousMilestone([], 7)).toBe(0);
	});
	it("the next one is that of the coming turn, or the end", () => {
		expect(nextMilestone(milestones, 0, 30)).toBe(4);
		expect(nextMilestone(milestones, 10, 30)).toBe(17);
		expect(nextMilestone(milestones, 17, 30)).toBe(30);
	});
});

describe("pauseBetween", () => {
	it("clamps the real gap and divides it by the speed", () => {
		expect(pauseBetween(1_000, 1_020, 1)).toBe(MIN_WAIT_MS);
		expect(pauseBetween(1_000, 61_000, 1)).toBe(MAX_WAIT_MS);
		expect(pauseBetween(1_000, 61_000, 4)).toBe(MAX_WAIT_MS / 4);
		expect(pauseBetween(0, 600, 2)).toBe(300);
	});
	it("without timestamps (the first event) waits the minimum", () => {
		expect(pauseBetween(undefined, 500, 1)).toBe(MIN_WAIT_MS);
	});
});

describe("moveDuration", () => {
	it("animates short steps and finishes before the minimum wait", () => {
		for (const v of [0.5, 1, 2, 4, 8]) {
			const d = moveDuration(5, 6, v);
			expect(d).toBeGreaterThan(0);
			expect(d).toBeLessThanOrEqual(MIN_WAIT_MS / v);
		}
		expect(moveDuration(6, 5, 1)).toBeGreaterThan(0);
	});
	it("does not animate a big jump or staying in place", () => {
		expect(moveDuration(0, 40, 1)).toBe(0);
		expect(moveDuration(7, 7, 1)).toBe(0);
	});
});

describe("newEvents", () => {
	const ev = (...seqs: number[]) => seqs.map((seq) => ({ seq }));
	it("one step forward brings the new event", () => {
		expect(newEvents(ev(1, 2, 3), ev(1, 2, 3, 4))).toEqual(ev(4));
		expect(newEvents(ev(1, 2, 3), ev(1, 2, 3, 4, 5))).toEqual(ev(4, 5));
	});
	it("with the window shifted it keeps working", () => {
		expect(newEvents(ev(2, 3, 4), ev(3, 4, 5))).toEqual(ev(5));
	});
	it("from the beginning, all those of a short step", () => {
		expect(newEvents(ev(), ev(7))).toEqual(ev(7));
		expect(newEvents(ev(), ev(1, 2, 3, 4, 5))).toEqual([]);
	});
	it("backwards, still, in a jump or unrelated: none", () => {
		expect(newEvents(ev(1, 2, 3), ev(1, 2))).toEqual([]);
		expect(newEvents(ev(1, 2, 3), ev(1, 2, 3))).toEqual([]);
		expect(newEvents(ev(1, 2, 3), ev(1, 2, 3, 4, 5, 6, 7))).toEqual([]);
		expect(newEvents(ev(1, 2, 3), ev(10, 11))).toEqual([]);
	});
});
