import { describe, expect, it } from "vitest";
import { isArchenemy, pendingPlaneswalk } from "../planar";

const die = (face: "planeswalk" | "caos" | "nada") =>
	({ cambio: { tipo: "dadoPlanar", cara: face, coste: 0, semillaAnimacion: 1 } }) as never;
const walk = { cambio: { tipo: "accion", accion: { que: "planeswalk" } } } as never;
const other = { cambio: { tipo: "accion", accion: { que: "pausar", si: true } } } as never;

describe("pendingPlaneswalk", () => {
	it("without rolls, no", () => {
		expect(pendingPlaneswalk([])).toBe(false);
		expect(pendingPlaneswalk([other])).toBe(false);
	});
	it("after a Planeswalk roll, yes (even if other things happen)", () => {
		expect(pendingPlaneswalk([die("planeswalk"), other])).toBe(true);
	});
	it("after chaos or nothing, no", () => {
		expect(pendingPlaneswalk([die("caos")])).toBe(false);
		expect(pendingPlaneswalk([die("nada")])).toBe(false);
	});
	it("once the Planeswalk is done, no", () => {
		expect(pendingPlaneswalk([die("planeswalk"), walk])).toBe(false);
	});
	it("the last roll rules", () => {
		expect(pendingPlaneswalk([die("planeswalk"), walk, die("caos")])).toBe(false);
		expect(pendingPlaneswalk([die("caos"), die("planeswalk")])).toBe(true);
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
