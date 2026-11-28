import { describe, expect, it } from "vitest";
import { isArchenemy, pendingPlaneswalk } from "../planar";

const die = (face: "planeswalk" | "caos" | "nada") =>
	({ cambio: { tipo: "dadoPlanar", cara: face, coste: 0, semillaAnimacion: 1 } }) as never;
const walk = { cambio: { tipo: "accion", accion: { que: "planeswalk" } } } as never;
const other = { cambio: { tipo: "accion", accion: { que: "pausar", si: true } } } as never;

describe("planeswalkPendiente", () => {
	it("sin tiradas, no", () => {
		expect(pendingPlaneswalk([])).toBe(false);
		expect(pendingPlaneswalk([other])).toBe(false);
	});
	it("tras una tirada con Planeswalk, sí (aunque pasen otras cosas)", () => {
		expect(pendingPlaneswalk([die("planeswalk"), other])).toBe(true);
	});
	it("tras caos o nada, no", () => {
		expect(pendingPlaneswalk([die("caos")])).toBe(false);
		expect(pendingPlaneswalk([die("nada")])).toBe(false);
	});
	it("ya hecho el Planeswalk, no", () => {
		expect(pendingPlaneswalk([die("planeswalk"), walk])).toBe(false);
	});
	it("manda la última tirada", () => {
		expect(pendingPlaneswalk([die("planeswalk"), walk, die("caos")])).toBe(false);
		expect(pendingPlaneswalk([die("caos"), die("planeswalk")])).toBe(true);
	});
});

describe("esArchienemigo", () => {
	it("solo el elegido", () => {
		expect(isArchenemy(1, 1)).toBe(true);
		expect(isArchenemy(1, 0)).toBe(false);
		expect(isArchenemy(null, 0)).toBe(false);
		expect(isArchenemy(0, null)).toBe(false);
	});
});
