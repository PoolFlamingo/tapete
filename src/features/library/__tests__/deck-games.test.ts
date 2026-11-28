import { describe, expect, it } from "vitest";
import { winRate } from "../deck-games";

describe("porcentajeVictorias", () => {
	it("redondea y no divide por cero", () => {
		expect(winRate(0, 0)).toBe(0);
		expect(winRate(3, 1)).toBe(33);
		expect(winRate(3, 2)).toBe(67);
		expect(winRate(4, 4)).toBe(100);
	});
});
