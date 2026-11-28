import { describe, expect, it } from "vitest";
import { tokenQuery } from "../token-query";

describe("tokenQuery", () => {
	it("color and power become filters, the rest is the name", () => {
		expect(tokenQuery("Green Beast")).toBe("Beast c:g");
		expect(tokenQuery("3/3 beast")).toBe("beast pow=3 tou=3");
		expect(tokenQuery("bestia verde 2/2")).toBe("bestia c:g pow=2 tou=2");
		expect(tokenQuery("white blue spirit")).toBe("spirit c:wu");
		expect(tokenQuery("*/4 wall")).toBe("wall tou=4");
	});
	it("a single word or Scryfall syntax are left as they are", () => {
		expect(tokenQuery("  Treasure ")).toBe("Treasure");
		expect(tokenQuery("t:goblin c:r")).toBe("t:goblin c:r");
		expect(tokenQuery('"Eldrazi Spawn"')).toBe('"Eldrazi Spawn"');
	});
});
