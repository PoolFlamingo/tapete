import { describe, expect, it } from "vitest";
import { isRecentCard, missedSince, playedBy, recentBySeat } from "../recent";

let n = 0;
const act = (who: number, action: unknown) =>
	({
		seq: ++n,
		actor: { type: "player", id: who },
		tMs: n,
		change: { type: "action", action },
	}) as never;
const move = (who: number, ...cards: number[]) => act(who, { type: "tap", cards, tapped: true });

describe("recentBySeat", () => {
	it("the last thing each one did and their last three cards", () => {
		const log = [
			move(1, 10),
			move(2, 20),
			move(1, 11),
			move(1, 12, 13),
			act(2, { type: "draw", n: 1 }),
		];
		const r = recentBySeat(log);
		expect(r[1]?.cards).toEqual([13, 12, 11]);
		expect(r[2]?.cards).toEqual([20]);
		expect(r[2]?.last).toBe(log[4]);
	});
	it("a card touched twice is counted once", () => {
		const r = recentBySeat([move(1, 10), move(1, 11), move(1, 10)]);
		expect(r[1]?.cards).toEqual([10, 11]);
	});
	it("chat, undoing and the table's events do not count", () => {
		expect(
			playedBy({
				seq: 1,
				actor: { type: "table" },
				tMs: 1,
				change: { type: "action", action: { type: "untapAll" } },
			} as never),
		).toBeNull();
		expect(playedBy(act(1, { type: "chat", text: "hi" }))).toBeNull();
		expect(
			playedBy({
				seq: 1,
				actor: { type: "player", id: 1 },
				tMs: 1,
				change: { type: "restore", undone: 3 },
			} as never),
		).toBeNull();
	});
	it("private notes are not shown here either", () => {
		expect(playedBy(act(1, { type: "addNote", private: true }))).toBeNull();
	});
});

describe("isRecentCard", () => {
	it("shines for others' cards, not for mine", () => {
		const log = [move(1, 10), move(2, 20)];
		expect(isRecentCard(log, 20, 1)).toBe(true);
		expect(isRecentCard(log, 10, 1)).toBe(false);
	});
});

describe("missedSince", () => {
	it("counts what others did while the window had no focus", () => {
		const a = move(2, 1);
		const log = [a, move(2, 2), move(1, 3), move(3, 4)];
		const seq = Number((a as { seq: number }).seq);
		expect(missedSince(log, seq, 1)).toEqual({
			count: 2,
			first: Number((log[1] as { seq: number }).seq),
		});
		expect(missedSince(log, 1e9, 1)).toEqual({ count: 0, first: null });
	});
});
