import { describe, expect, it } from "vitest";
import { nextTokenSize, TOKEN_SIZES } from "../dialogs/tokens";
import { coinTally } from "../dice/result";
import { isMixed, pileSize, withTheirPile } from "../piles";

const c = (id: number, amount = 1, groupedUnder: number | null = null) => ({
	id,
	amount,
	groupedUnder,
});

describe("piles", () => {
	it("a pile of real cards counts the base and those under it", () => {
		const cards = { 1: c(1), 2: c(2, 1, 1), 3: c(3, 1, 1), 4: c(4) } as never;
		expect(pileSize({ cards }, c(1))).toBe(3);
		expect(pileSize({ cards }, c(4))).toBe(1);
		// The one under it is not a pile.
		expect(pileSize({ cards }, c(2, 1, 1))).toBe(1);
	});
	it("a pile of identical tokens, its amount", () => {
		expect(pileSize({ cards: {} }, c(7, 5))).toBe(5);
	});
	it("tokens that are not alike count with the amount of each one", () => {
		const cards = { 1: c(1, 2), 2: c(2, 3, 1), 3: c(3, 1, 1) } as never;
		expect(pileSize({ cards }, c(1, 2))).toBe(6);
	});
	it("a pile of tokens is one thing; in one of real cards, only the one on top", () => {
		const card = (id: number, name: string, isToken: boolean, groupedUnder: number | null) => ({
			...c(id, 1, groupedUnder),
			isToken,
			origin: { name },
		});
		const cards = {
			1: card(1, "Cat", true, null),
			2: card(2, "Cat", true, 1),
			3: card(3, "Plains", false, 1),
			4: card(4, "Plains", false, null),
			5: card(5, "Plains", false, 4),
		} as never;
		expect(isMixed({ cards }, 1)).toBe(true);
		expect(isMixed({ cards }, 4)).toBe(false);
		expect(withTheirPile({ cards }, [1])).toEqual([1, 2]);
		expect(withTheirPile({ cards }, [1, 2, 4])).toEqual([1, 2, 4]);
		// The one under it, by itself, is only that one.
		expect(withTheirPile({ cards }, [2])).toEqual([2]);
	});
});

describe("several coins (Yusri)", () => {
	it("counts the flips won and lost; with Krark's Thumbs, won if any is heads", () => {
		expect(coinTally([[true], [false], [true]])).toEqual({ won: 2, lost: 1 });
		expect(
			coinTally([
				[false, true],
				[false, false],
			]),
		).toEqual({ won: 1, lost: 1 });
	});
});

describe("the size of the tokens", () => {
	it("goes up and down a step, within the sizes", () => {
		expect(nextTokenSize(TOKEN_SIZES[0], 1)).toBe(TOKEN_SIZES[1]);
		expect(nextTokenSize(TOKEN_SIZES[0], -1)).toBe(TOKEN_SIZES[0]);
		const last = TOKEN_SIZES[TOKEN_SIZES.length - 1];
		expect(nextTokenSize(last, 1)).toBe(last);
		// A size saved by another version goes to the nearest one.
		expect(nextTokenSize(120, -1)).toBe(TOKEN_SIZES[0]);
	});
});
