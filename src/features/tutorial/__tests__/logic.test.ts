import { describe, expect, it } from "vitest";
import { applyFormFactor, type BaseStep, cardPlacement, MARGIN, mobileSide } from "../logic";

describe("cardPlacement", () => {
	it("without a zone, in the center", () => {
		expect(cardPlacement(null, 200, 1000, 800)).toEqual({ left: 340, top: 300 });
	});
	it("to the right of the zone if it fits", () => {
		const s = cardPlacement({ x: 100, y: 100, w: 200, h: 100 }, 200, 1200, 800);
		expect(s.left).toBe(314);
		expect(s.top).toBe(100);
	});
	it("below when it does not fit on the sides", () => {
		const s = cardPlacement({ x: 20, y: 20, w: 360, h: 40 }, 150, 400, 800);
		expect(s.top).toBe(74);
	});
	it("does not go off the bottom", () => {
		const s = cardPlacement({ x: 800, y: 780, w: 100, h: 10 }, 200, 1200, 800);
		expect(s.top).toBeLessThanOrEqual(800 - 200 - MARGIN);
	});
});

describe("mobileSide", () => {
	it("the card goes on the opposite side from the zone", () => {
		expect(mobileSide({ x: 0, y: 700, w: 100, h: 50 }, 900)).toBe("arriba");
		expect(mobileSide({ x: 0, y: 20, w: 100, h: 50 }, 900)).toBe("abajo");
	});
	it("without a zone, at the bottom", () => {
		expect(mobileSide(null, 900)).toBe("abajo");
	});
});

describe("applyFormFactor", () => {
	const steps: BaseStep[] = [
		{ ancla: "a", titulo: "T", texto: "con clic derecho" },
		{
			ancla: "b",
			titulo: "U",
			texto: "con teclas",
			tactil: { titulo: "U2", texto: "con una pulsación larga", ancla: "c" },
		},
		{ ancla: "d", titulo: "V", texto: "x", tactil: { ancla: "" } },
	];
	it("with a mouse it leaves the steps as they are (without the tactil key)", () => {
		const r = applyFormFactor(steps, false);
		expect(r[1]).toEqual({ ancla: "b", titulo: "U", texto: "con teclas" });
		expect("tactil" in (r[0] ?? {})).toBe(false);
	});
	it("with a finger it changes text, title and anchor; with no change the step stays the same", () => {
		const r = applyFormFactor(steps, true);
		expect(r[0]).toEqual({ ancla: "a", titulo: "T", texto: "con clic derecho" });
		expect(r[1]).toEqual({ ancla: "c", titulo: "U2", texto: "con una pulsación larga" });
	});
	it("empty anchor = no zone", () => {
		expect(applyFormFactor(steps, true)[2]?.ancla).toBeUndefined();
	});
});
