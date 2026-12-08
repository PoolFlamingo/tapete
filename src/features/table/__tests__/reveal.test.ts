import { describe, expect, it } from "vitest";
import { digPlan, kindOf } from "../dialogs/reveal";

describe("type selector of Reveal and cast", () => {
	it("a listed type goes as is, in English, to the filter", () => {
		expect(kindOf("Creature", "Elf")).toBe("Creature");
		expect(kindOf("Basic Land", "")).toBe("Basic Land");
	});

	it("“Other type or subtype” sends what is written", () => {
		expect(kindOf("other", "Equipment")).toBe("Equipment");
	});

	it("“Any type” leaves the custom dig without a type filter", () => {
		const plan = digPlan("custom", 0, kindOf("any", "Elf"), 1, "bottom", {
			nonLand: true,
			legendary: false,
		});
		expect(plan.filter.kind).toBeNull();
	});

	it("“until a type” looks for the chosen one", () => {
		const plan = digPlan("until", 3, kindOf("Instant", ""), 2, "graveyard", {
			nonLand: false,
			legendary: false,
		});
		expect(plan.filter.kind).toBe("Instant");
		expect(plan.stopAfter).toBe(2);
	});
});
