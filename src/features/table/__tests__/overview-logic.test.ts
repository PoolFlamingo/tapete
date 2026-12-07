import { describe, expect, it } from "vitest";
import { damageMatrix } from "../overview-logic";

describe("damageMatrix", () => {
	it("groups each commander's damage by the player that owns it", () => {
		const cards = { 10: { owner: 1 }, 11: { owner: 1 }, 20: { owner: 2 } };
		const players = {
			0: { commanderDamage: { 10: 5, 11: 3, 20: 7 } },
			1: { commanderDamage: { 20: 2 } },
			2: { commanderDamage: {} },
		};
		expect(damageMatrix(players, [0, 1, 2], cards)).toEqual({
			0: { 1: 8, 2: 7 },
			1: { 2: 2 },
			2: {},
		});
	});
	it("ignores zero damage and commanders that no longer exist", () => {
		expect(
			damageMatrix({ 0: { commanderDamage: { 5: 0, 6: 4 } } }, [0], { 5: { owner: 1 } }),
		).toEqual({ 0: {} });
	});
});
