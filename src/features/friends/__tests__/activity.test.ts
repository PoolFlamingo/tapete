// @vitest-environment happy-dom
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";

const call = vi.hoisted(() => vi.fn(() => Promise.resolve(null)));
vi.mock("@/lib/ipc", () => ({ call }));

import { watchActivity } from "../activity";

const move = (x: number) =>
	window.dispatchEvent(new MouseEvent("pointermove", { screenX: x, screenY: 1 }));

describe("the app is being used", () => {
	let stop = () => {};
	beforeEach(() => {
		vi.useFakeTimers();
		vi.setSystemTime(1_000_000);
		call.mockClear();
		stop = watchActivity();
	});
	afterEach(() => {
		stop();
		vi.useRealTimers();
	});

	it("is told once every 30 s at most", () => {
		move(1);
		move(2);
		window.dispatchEvent(new KeyboardEvent("keydown", { key: "a" }));
		expect(call).toHaveBeenCalledTimes(1);
		vi.advanceTimersByTime(30_000);
		move(3);
		expect(call).toHaveBeenCalledTimes(2);
	});

	it("a move with the mouse still does not count", () => {
		move(1);
		vi.advanceTimersByTime(60_000);
		move(1);
		expect(call).toHaveBeenCalledTimes(1);
		window.dispatchEvent(new KeyboardEvent("keydown", { key: "a" }));
		expect(call).toHaveBeenCalledTimes(2);
	});

	it("after stopping, nothing", () => {
		stop();
		move(1);
		expect(call).not.toHaveBeenCalled();
	});
});
