import { describe, expect, it } from "vitest";
import type { TableStep } from "@/bindings/TableStep";
import { canMoveStep, currentStep, nextStep, STEPS, shouldEnterCombat } from "../steps";

type Input = Parameters<typeof currentStep>[0];

function state(over: {
	steps?: boolean;
	step?: TableStep | null;
	number?: number;
	active?: number;
	me?: number | null;
	mulligan?: boolean;
	end?: boolean;
}): Input {
	return {
		me: over.me === undefined ? 0 : over.me,
		variants: { steps: over.steps ?? true } as Input["variants"],
		general: {
			end: over.end ? {} : null,
			mulligan: over.mulligan ? {} : null,
			turn: { number: over.number ?? 1, active: over.active ?? 0, step: over.step },
		},
	} as unknown as Input;
}

describe("phases", () => {
	it("there is no step without the variant, before the start or after the end", () => {
		expect(currentStep(state({ steps: false }))).toBeNull();
		expect(currentStep(state({ number: 0 }))).toBeNull();
		expect(currentStep(state({ mulligan: true }))).toBeNull();
		expect(currentStep(state({ end: true }))).toBeNull();
	});

	it("a turn without a stored step is at the beginning", () => {
		expect(currentStep(state({}))).toBe("beginning");
		expect(currentStep(state({ step: "combat" }))).toBe("combat");
	});

	it("only the active player moves it", () => {
		expect(canMoveStep(state({ active: 0, me: 0 }))).toBe(true);
		expect(canMoveStep(state({ active: 1, me: 0 }))).toBe(false);
		expect(canMoveStep(state({ me: null }))).toBe(false);
	});

	it("goes in order and the last one has no next", () => {
		expect(STEPS.map((s) => nextStep(s))).toEqual(["main1", "combat", "main2", "end", null]);
	});

	it("attacking goes to Combat only from before it", () => {
		expect(shouldEnterCombat(state({ step: "beginning" }))).toBe(true);
		expect(shouldEnterCombat(state({ step: "main1" }))).toBe(true);
		expect(shouldEnterCombat(state({ step: "combat" }))).toBe(false);
		expect(shouldEnterCombat(state({ step: "main2" }))).toBe(false);
		expect(shouldEnterCombat(state({ step: "main1", active: 1, me: 0 }))).toBe(false);
		expect(shouldEnterCombat(state({ steps: false }))).toBe(false);
	});
});
