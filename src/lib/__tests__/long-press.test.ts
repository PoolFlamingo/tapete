import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import { createDetector } from "@/lib/long-press";

describe("createDetector", () => {
	beforeEach(() => vi.useFakeTimers());
	afterEach(() => vi.useRealTimers());

	it("fires after 500 ms still, with where it started", () => {
		const f = vi.fn();
		const d = createDetector(f);
		d.start(10, 20);
		vi.advanceTimersByTime(499);
		expect(f).not.toHaveBeenCalled();
		vi.advanceTimersByTime(1);
		expect(f).toHaveBeenCalledWith(10, 20);
		expect(d.consume()).toBe(true);
		expect(d.consume()).toBe(false);
	});

	it("does not fire if the finger moves more than 8 px", () => {
		const f = vi.fn();
		const d = createDetector(f);
		d.start(0, 0);
		d.mover(9, 0);
		vi.advanceTimersByTime(1000);
		expect(f).not.toHaveBeenCalled();
		expect(d.consume()).toBe(false);
	});

	it("tolerates a tremor of 8 px or less", () => {
		const f = vi.fn();
		const d = createDetector(f);
		d.start(0, 0);
		d.mover(5, 6);
		vi.advanceTimersByTime(500);
		expect(f).toHaveBeenCalledTimes(1);
	});

	it("does not fire if released earlier", () => {
		const f = vi.fn();
		const d = createDetector(f);
		d.start(0, 0);
		vi.advanceTimersByTime(300);
		d.cancel();
		vi.advanceTimersByTime(1000);
		expect(f).not.toHaveBeenCalled();
	});

	it("starting again resets the count", () => {
		const f = vi.fn();
		const d = createDetector(f);
		d.start(0, 0);
		vi.advanceTimersByTime(400);
		d.start(50, 50);
		vi.advanceTimersByTime(400);
		expect(f).not.toHaveBeenCalled();
		vi.advanceTimersByTime(100);
		expect(f).toHaveBeenCalledWith(50, 50);
	});
});
