import { afterEach, describe, expect, it } from "vitest";
import { useTable } from "@/stores/table-store";
import {
	enlargedWidth,
	enlargeHandlers,
	hasHover,
	hoverAfter,
	mobileEnlargedSize,
} from "../enlarge";

const enlargeEvent = (pointerType: string) => ({ pointerType }) as never;

describe("leer una carta en grande", () => {
	afterEach(() => useTable.setState({ sobre: null }));

	it("con el ratón y el lápiz hay «encima»; con el dedo no", () => {
		expect(hasHover("mouse")).toBe(true);
		expect(hasHover("pen")).toBe(true);
		expect(hasHover("touch")).toBe(false);
	});

	it("con el ratón, entrar la pone y salir la quita (solo si sigue siendo ella)", () => {
		expect(hoverAfter(null, 5, "entra", "mouse")).toBe(5);
		expect(hoverAfter(5, 5, "sale", "mouse")).toBeNull();
		// Ya se pasó a otra: salir de la primera no la quita.
		expect(hoverAfter(7, 5, "sale", "mouse")).toBeUndefined();
		// Un clic no cambia nada.
		expect(hoverAfter(null, 5, "toque", "mouse")).toBeUndefined();
	});

	it("con el dedo, solo cuenta el toque; entrar y salir (bajar y subir el dedo) no", () => {
		expect(hoverAfter(null, 5, "entra", "touch")).toBeUndefined();
		expect(hoverAfter(5, 5, "sale", "touch")).toBeUndefined();
		expect(hoverAfter(null, 5, "toque", "touch")).toBe(5);
		// Tocar otra la cambia; tocar la misma la deja.
		expect(hoverAfter(5, 8, "toque", "touch")).toBe(8);
		expect(hoverAfter(5, 5, "toque", "touch")).toBe(5);
	});

	it("los manejadores escriben en el store", () => {
		const m = enlargeHandlers(3);
		m.onPointerEnter(enlargeEvent("mouse"));
		expect(useTable.getState().sobre).toBe(3);
		m.onPointerLeave(enlargeEvent("mouse"));
		expect(useTable.getState().sobre).toBeNull();
		m.onPointerEnter(enlargeEvent("touch"));
		m.onPointerUp(enlargeEvent("touch"));
		expect(useTable.getState().sobre).toBe(3);
		m.onPointerLeave(enlargeEvent("touch"));
		expect(useTable.getState().sobre).toBe(3);
	});

	it("sin toque propio, soltar el dedo no la lee (lo hace el gesto de la carta)", () => {
		const m = enlargeHandlers(3, false);
		m.onPointerUp(enlargeEvent("touch"));
		expect(useTable.getState().sobre).toBeNull();
		expect(m["data-lee"]).toBe("");
	});
});

describe("el ancho de la vista grande", () => {
	it("el de Ajustes si cabe de arriba abajo; si no, el que cabe", () => {
		expect(enlargedWidth(320, 1080)).toBe(320);
		// Un móvil en horizontal: 411 de alto.
		expect(enlargedWidth(320, 411)).toBe(248);
		// Con el panel de estado debajo, menos.
		expect(enlargedWidth(320, 411, 120)).toBe(162);
		expect(enlargedWidth(320, 100)).toBe(120);
	});
});

describe("la carta en grande en un móvil", () => {
	const inner = (
		r: { ancho: number; alto: number },
		w: number,
		h: number,
		faces: number,
		horizontal: boolean,
	) => {
		expect(Math.abs(r.alto / r.ancho - 88 / 63)).toBeLessThan(0.02);
		if (horizontal) {
			expect(r.alto).toBeLessThanOrEqual(h - 16);
			expect(faces * r.ancho + (faces - 1) * 8 + 48 + 16).toBeLessThanOrEqual(w);
		} else {
			expect(faces * r.ancho + (faces - 1) * 8).toBeLessThanOrEqual(w - 16);
			expect(r.alto + 48 + 16).toBeLessThanOrEqual(h);
		}
	};

	it("de lado ocupa el alto y deja sitio a la X al lado", () => {
		const r = mobileEnlargedSize(873, 392, true, 1, false);
		expect(r.alto).toBeGreaterThan(360);
		inner(r, 873, 392, 1, true);
	});

	it("de lado, con dos caras y panel, se encoge para caber a lo ancho", () => {
		const r = mobileEnlargedSize(640, 360, true, 2, true);
		inner(r, 640 - 184, 360, 2, true);
	});

	it("de pie ocupa el ancho y deja la X debajo", () => {
		const r = mobileEnlargedSize(392, 873, false, 1, true);
		expect(r.ancho).toBe(376);
		inner(r, 392, 873, 1, false);
		inner(mobileEnlargedSize(392, 600, false, 2, false), 392, 600, 2, false);
		// Muy baja: manda el alto.
		const short = mobileEnlargedSize(392, 420, false, 1, true);
		expect(short.alto).toBeLessThanOrEqual(420 - 16 - 48 - 120);
	});
});
