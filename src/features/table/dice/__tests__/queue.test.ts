import { describe, expect, it } from "vitest";
import type { Event } from "@/bindings/Event";
import { rollFrom } from "../queue";

const coins = (coinFlips: boolean[][], untilLost: boolean) =>
	({
		seq: 7,
		actor: { type: "player", id: 0 },
		tMs: 0,
		change: { type: "coins", coinFlips, untilLost, animationSeed: 1 },
	}) as Event;

describe("the coins that fall", () => {
	it("several at once (Yusri): all of them", () => {
		const r = rollFrom(coins([[true], [false], [true]], false));
		expect(r?.pieces.map((p) => p.shape === "coin" && p.face)).toEqual([true, false, true]);
	});
	it("until you lose: only the last batch, the one that lost", () => {
		const r = rollFrom(coins([[true], [true], [false]], true));
		expect(r?.pieces).toHaveLength(1);
	});
});
