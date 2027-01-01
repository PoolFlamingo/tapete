import { describe, expect, it } from "vitest";
import { turnClock } from "../table-bar";

describe("the clock of the turn", () => {
	it("stands still while the game is paused and goes on from there", () => {
		const turn = { sinceMs: 100_000 };
		expect(turnClock(turn, 165_000)).toBe("1:05");
		// Paused after 30 s: an hour later it still says so.
		expect(turnClock({ ...turn, pausedAt: 130_000 }, 3_730_000)).toBe("0:30");
		expect(turnClock({ ...turn, pausedMs: 3_600_000 }, 3_740_000)).toBe("0:40");
	});
});
