import { describe, expect, it } from "vitest";
import { forcedFormFactor, formFactorFor, sizeForWidth } from "@/lib/form-factor";

const base = {
	ancho: 1440,
	alto: 900,
	puntero_grueso: false,
	plataforma: "escritorio" as const,
	forzado: null,
};

describe("tamanoPorAncho", () => {
	it("corta en 640 y 1024", () => {
		expect(sizeForWidth(412)).toBe("movil");
		expect(sizeForWidth(639)).toBe("movil");
		expect(sizeForWidth(640)).toBe("tableta");
		expect(sizeForWidth(1023)).toBe("tableta");
		expect(sizeForWidth(1024)).toBe("escritorio");
		expect(sizeForWidth(1280)).toBe("escritorio");
	});
});

describe("formatoDe", () => {
	it("un ordenador con ratón no es táctil", () => {
		expect(formFactorFor(base)).toEqual({ tamano: "escritorio", tactil: false, horizontal: true });
	});

	it("Android es táctil aunque el puntero no se declare grueso", () => {
		const f = formFactorFor({ ...base, ancho: 412, alto: 915, plataforma: "android" });
		expect(f).toEqual({ tamano: "movil", tactil: true, horizontal: false });
	});

	it("una pantalla táctil de escritorio sí lo es", () => {
		expect(formFactorFor({ ...base, puntero_grueso: true }).tactil).toBe(true);
	});

	it("girar la tableta cambia horizontal y no el tamaño si el ancho sigue siendo de tableta", () => {
		const h = formFactorFor({ ...base, ancho: 1000, alto: 800, plataforma: "android" });
		const v = formFactorFor({ ...base, ancho: 800, alto: 1000, plataforma: "android" });
		expect(h.horizontal).toBe(true);
		expect(v.horizontal).toBe(false);
		expect(h.tamano).toBe("tableta");
		expect(v.tamano).toBe("tableta");
	});

	it("la tableta de 1280 dp en horizontal sale como escritorio y en vertical como tableta", () => {
		expect(formFactorFor({ ...base, ancho: 1280, alto: 800, plataforma: "android" }).tamano).toBe(
			"escritorio",
		);
		expect(formFactorFor({ ...base, ancho: 800, alto: 1280, plataforma: "android" }).tamano).toBe(
			"tableta",
		);
	});

	it("un teléfono de lado (914 × 411 dp) es un móvil aunque mida más de 640 de ancho", () => {
		const f = formFactorFor({ ...base, ancho: 914, alto: 411, plataforma: "android" });
		expect(f).toEqual({ tamano: "movil", tactil: true, horizontal: true });
		// Una tableta no: su lado corto pasa de 600.
		expect(formFactorFor({ ...base, ancho: 960, alto: 600, plataforma: "android" }).tamano).toBe(
			"tableta",
		);
		// Y un ordenador con el ratón, por baja que sea la ventana, tampoco.
		expect(formFactorFor({ ...base, ancho: 800, alto: 500 }).tamano).toBe("tableta");
	});

	it("forzar el formato manda sobre el ancho y activa lo táctil", () => {
		const f = formFactorFor({ ...base, forzado: "movil" });
		expect(f.tamano).toBe("movil");
		expect(f.tactil).toBe(true);
	});
});

describe("formatoForzado", () => {
	it("solo acepta movil y tableta", () => {
		expect(forcedFormFactor("movil")).toBe("movil");
		expect(forcedFormFactor("tableta")).toBe("tableta");
		expect(forcedFormFactor("escritorio")).toBeNull();
		expect(forcedFormFactor(undefined)).toBeNull();
	});
});
