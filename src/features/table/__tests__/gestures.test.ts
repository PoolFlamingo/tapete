import { describe, expect, it } from "vitest";
import { layoutBoard, MAX_POS } from "../board-layout";
import { dropDestination, exceedsThreshold } from "../drag";
import {
	clampView,
	createClickAfterMenuFilter,
	createDoubleTap,
	FULL_VIEW,
	isDrag,
	isFullView,
	MAX_ZOOM,
	thresholdFor,
	transformBetween,
	twoFingerView,
	withView,
} from "../gestures";

describe("arrastrar con el dedo", () => {
	it("con el dedo hace falta moverse más de 8 px; con el ratón, 5", () => {
		expect(thresholdFor("touch")).toBe(8);
		expect(thresholdFor("mouse")).toBe(5);
		expect(isDrag("touch", 7, 0)).toBe(false);
		expect(isDrag("touch", 6, 6)).toBe(true);
		expect(isDrag("mouse", 5, 0)).toBe(true);
		expect(exceedsThreshold(6, 0)).toBe(true);
		expect(exceedsThreshold(6, 0, "touch")).toBe(false);
	});
});

describe("doble toque", () => {
	it("dos toques seguidos en la misma carta son un doble toque, y el tercero empieza de cero", () => {
		const d = createDoubleTap(300, 30);
		expect(d.toque(1, 1000, 10, 10)).toBe(false);
		expect(d.toque(1, 1200, 14, 12)).toBe(true);
		expect(d.toque(1, 1300, 14, 12)).toBe(false);
	});
	it("otra carta, demasiado tarde o demasiado lejos no cuentan", () => {
		const d = createDoubleTap(300, 30);
		d.toque(1, 0, 0, 0);
		expect(d.toque(2, 100, 0, 0)).toBe(false);
		expect(d.toque(2, 600, 0, 0)).toBe(false);
		expect(d.toque(2, 700, 100, 0)).toBe(false);
		d.olvidar();
		expect(d.toque(2, 710, 100, 0)).toBe(false);
	});
});

describe("mover y acercar el tablero con dos dedos", () => {
	const W = 800;
	const H = 400;
	const a = { x: 300, y: 200 };
	const b = { x: 500, y: 200 };

	it("sin mover los dedos, la vista no cambia", () => {
		const v = twoFingerView({ vista: FULL_VIEW, a, b }, { a, b }, W, H);
		expect(isFullView(v)).toBe(true);
	});

	it("separar los dedos acerca, alrededor del medio de los dedos", () => {
		const v = twoFingerView(
			{ vista: FULL_VIEW, a, b },
			{ a: { x: 200, y: 200 }, b: { x: 600, y: 200 } },
			W,
			H,
		);
		expect(v.s).toBe(2);
		// El punto (400, 200) sigue bajo el medio de los dedos (400, 200).
		expect(v.tx + 400 * v.s).toBeCloseTo(400);
		expect(v.ty + 200 * v.s).toBeCloseTo(200);
	});

	it("no se acerca más del máximo ni se aleja de 1", () => {
		const near = twoFingerView(
			{ vista: FULL_VIEW, a, b },
			{ a: { x: 0, y: 200 }, b: { x: 800, y: 200 } },
			W,
			H,
		);
		expect(near.s).toBe(MAX_ZOOM);
		const far = twoFingerView(
			{ vista: { s: 2, tx: -100, ty: -50 }, a, b },
			{ a: { x: 395, y: 200 }, b: { x: 405, y: 200 } },
			W,
			H,
		);
		expect(far.s).toBe(1);
		expect(isFullView(far)).toBe(true);
	});

	it("mover los dos dedos corre el campo, sin dejar hueco en los bordes", () => {
		const base = { s: 2, tx: -400, ty: -200 };
		const v = twoFingerView(
			{ vista: base, a, b },
			{ a: { x: 350, y: 220 }, b: { x: 550, y: 220 } },
			W,
			H,
		);
		expect(v.s).toBe(2);
		expect(v.tx).toBe(-350);
		expect(v.ty).toBe(-180);
		const out = twoFingerView(
			{ vista: base, a, b },
			{ a: { x: 2000, y: 2000 }, b: { x: 2200, y: 2000 } },
			W,
			H,
		);
		expect(out.tx).toBe(0);
		expect(out.ty).toBe(0);
	});

	it("limitarVista deja el campo cubriendo la pantalla", () => {
		const v = clampView({ s: 2, tx: -5000, ty: 100 }, W, H);
		expect(v).toEqual({ s: 2, tx: -W, ty: 0 });
		expect(clampView({ s: 9, tx: 0, ty: 0 }, W, H).s).toBe(MAX_ZOOM);
	});

	it("el transform de CSS lleva lo pintado con una vista a como se vería con otra", () => {
		expect(transformBetween(FULL_VIEW, { s: 2, tx: -100, ty: -40 })).toBe(
			"translate(-100px, -40px) scale(2)",
		);
		// Del doble al doble corrido: sin escala, solo el corrimiento.
		expect(transformBetween({ s: 2, tx: -100, ty: -40 }, { s: 2, tx: -150, ty: -40 })).toBe(
			"translate(-50px, 0px) scale(1)",
		);
	});
});

describe("la disposición con zoom", () => {
	it("sin zoom es la misma; con zoom, el campo ampliado y las cartas más grandes", () => {
		const d = layoutBoard(1000, 500);
		expect(withView(d, FULL_VIEW)).toBe(d);
		const z = withView(d, { s: 2, tx: -200, ty: -50 });
		expect(z.campo).toEqual({ x: -200, y: -50, w: d.campo.w * 2, h: d.campo.h * 2 });
		expect(z.visible).toEqual(d.campo);
		expect(z.carta.w).toBe(d.carta.w * 2);
		// La mano y las zonas no se tocan.
		expect(z.mano).toEqual(d.mano);
		expect(z.zonas).toEqual(d.zonas);
	});

	it("soltar en el campo ampliado da la posición del motor correcta, y la mano sigue siendo la mano", () => {
		const d = layoutBoard(1000, 500);
		const z = withView(d, { s: 2, tx: -300, ty: 0 });
		// El punto (300, 100) de pantalla es el (600, 100) del campo ampliado: el (300, 50) del entero.
		const destinationOf = dropDestination(z, 300, 100);
		expect(destinationOf?.zona).toEqual({ tipo: "de", zona: "campo" });
		if (destinationOf?.sitio.tipo !== "enCampo") throw new Error("no es del campo");
		expect(destinationOf.sitio.valor.x).toBe(Math.round((600 / (d.campo.w * 2)) * MAX_POS));
		// Un punto de la mano no cae en el campo aunque el campo ampliado lo cubra.
		const inHand = dropDestination(z, d.mano.x + 20, d.mano.y + 20);
		expect(inHand?.zona).toMatchObject({ zona: "mano" });
	});
});

describe("el clic que llega al soltar tras abrir un menú", () => {
	it("se descarta una vez y los clics normales pasan", () => {
		const f = createClickAfterMenuFilter();
		expect(f.clic()).toBe(false);
		// Mantener pulsado: baja el dedo, sale el menú, se suelta y llega el clic.
		f.bajar();
		f.menu();
		expect(f.clic()).toBe(true);
		expect(f.clic()).toBe(false);
	});
	it("otro toque de por medio (elegir una opción del menú) deja pasar su clic", () => {
		const f = createClickAfterMenuFilter();
		f.menu();
		f.bajar();
		expect(f.clic()).toBe(false);
	});
});
