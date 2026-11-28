import { describe, expect, it } from "vitest";
import { forcedFormFactor, formFactorFor, sizeForWidth } from "@/lib/form-factor";

const base = {
	ancho: 1440,
	alto: 900,
	puntero_grueso: false,
	plataforma: "escritorio" as const,
	forzado: null,
};

describe("sizeForWidth", () => {
	it("breaks at 640 and 1024", () => {
		expect(sizeForWidth(412)).toBe("movil");
		expect(sizeForWidth(639)).toBe("movil");
		expect(sizeForWidth(640)).toBe("tableta");
		expect(sizeForWidth(1023)).toBe("tableta");
		expect(sizeForWidth(1024)).toBe("escritorio");
		expect(sizeForWidth(1280)).toBe("escritorio");
	});
});

describe("formFactorFor", () => {
	it("a computer with a mouse is not touch", () => {
		expect(formFactorFor(base)).toEqual({ tamano: "escritorio", tactil: false, horizontal: true });
	});

	it("Android is touch even if the pointer is not declared coarse", () => {
		const f = formFactorFor({ ...base, ancho: 412, alto: 915, plataforma: "android" });
		expect(f).toEqual({ tamano: "movil", tactil: true, horizontal: false });
	});

	it("a desktop touch screen is", () => {
		expect(formFactorFor({ ...base, puntero_grueso: true }).tactil).toBe(true);
	});

	it("rotating the tablet changes landscape and not the size if the width is still tablet", () => {
		const h = formFactorFor({ ...base, ancho: 1000, alto: 800, plataforma: "android" });
		const v = formFactorFor({ ...base, ancho: 800, alto: 1000, plataforma: "android" });
		expect(h.horizontal).toBe(true);
		expect(v.horizontal).toBe(false);
		expect(h.tamano).toBe("tableta");
		expect(v.tamano).toBe("tableta");
	});

	it("the 1280 dp tablet is desktop in landscape and tablet in portrait", () => {
		expect(formFactorFor({ ...base, ancho: 1280, alto: 800, plataforma: "android" }).tamano).toBe(
			"escritorio",
		);
		expect(formFactorFor({ ...base, ancho: 800, alto: 1280, plataforma: "android" }).tamano).toBe(
			"tableta",
		);
	});

	it("a phone sideways (914 × 411 dp) is a phone even if wider than 640", () => {
		const f = formFactorFor({ ...base, ancho: 914, alto: 411, plataforma: "android" });
		expect(f).toEqual({ tamano: "movil", tactil: true, horizontal: true });
		// A tablet is not: its short side is over 600.
		expect(formFactorFor({ ...base, ancho: 960, alto: 600, plataforma: "android" }).tamano).toBe(
			"tableta",
		);
		// Nor is a computer with a mouse, however short the window.
		expect(formFactorFor({ ...base, ancho: 800, alto: 500 }).tamano).toBe("tableta");
	});

	it("forcing the form factor overrides the width and turns on touch", () => {
		const f = formFactorFor({ ...base, forzado: "movil" });
		expect(f.tamano).toBe("movil");
		expect(f.tactil).toBe(true);
	});
});

describe("forcedFormFactor", () => {
	it("only accepts movil and tableta", () => {
		expect(forcedFormFactor("movil")).toBe("movil");
		expect(forcedFormFactor("tableta")).toBe("tableta");
		expect(forcedFormFactor("escritorio")).toBeNull();
		expect(forcedFormFactor(undefined)).toBeNull();
	});
});
