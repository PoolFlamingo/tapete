import { describe, expect, it } from "vitest";
import { isArchenemy, pendingPlaneswalk } from "../planar";

const die = (face: "planeswalk" | "chaos" | "nada") =>
	({ change: { type: "planarDie", face: face, cost: 0, animationSeed: 1 } }) as never;
const walk = { change: { type: "action", action: { type: "planeswalk" } } } as never;
const other = { change: { type: "action", action: { type: "pause", value: true } } } as never;

describe("pendingPlaneswalk", () => {
	it("without rolls, no", () => {
		expect(pendingPlaneswalk([])).toBe(false);
		expect(pendingPlaneswalk([other])).toBe(false);
	});
	it("after a Planeswalk roll, yes (even if other things happen)", () => {
		expect(pendingPlaneswalk([die("planeswalk"), other])).toBe(true);
	});
	it("after chaos or nothing, no", () => {
		expect(pendingPlaneswalk([die("chaos")])).toBe(false);
		expect(pendingPlaneswalk([die("nada")])).toBe(false);
	});
	it("once the Planeswalk is done, no", () => {
		expect(pendingPlaneswalk([die("planeswalk"), walk])).toBe(false);
	});
	it("the last roll rules", () => {
		expect(pendingPlaneswalk([die("planeswalk"), walk, die("chaos")])).toBe(false);
		expect(pendingPlaneswalk([die("chaos"), die("planeswalk")])).toBe(true);
	});
});

describe("isArchenemy", () => {
	it("only the chosen one", () => {
		expect(isArchenemy(1, 1)).toBe(true);
		expect(isArchenemy(1, 0)).toBe(false);
		expect(isArchenemy(null, 0)).toBe(false);
		expect(isArchenemy(0, null)).toBe(false);
	});
});
