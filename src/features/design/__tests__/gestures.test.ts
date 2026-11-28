import { describe, expect, it } from "vitest";
import { createGestures, gestureChange } from "../gestures";

describe("createGestures", () => {
	it("with one finger it only drags, no pinch", () => {
		const g = createGestures();
		g.bajar(1, 100, 100);
		g.mover(1, 110, 95);
		expect(g.tomar()).toEqual({ dx: 10, dy: -5, escala: 1 });
		expect(g.tomar()).toEqual({ dx: 0, dy: 0, escala: 1 });
		expect(g.cantidad()).toBe(1);
	});

	it("several movements between two reads are merged into one", () => {
		const g = createGestures();
		g.bajar(1, 0, 0);
		g.mover(1, 4, 0);
		g.mover(1, 10, 3);
		expect(g.tomar()).toEqual({ dx: 10, dy: 3, escala: 1 });
	});

	it("with two fingers moving apart, scale > 1 and the center does not move", () => {
		const g = createGestures();
		g.bajar(1, 90, 100);
		g.bajar(2, 110, 100);
		// Each finger moves 10 px away: from 20 to 40 apart. They arrive as two movements, but are
		// counted together.
		g.mover(1, 80, 100);
		g.mover(2, 120, 100);
		const r = g.tomar();
		expect(r?.escala).toBeCloseTo(40 / 20);
		expect(r?.dx).toBeCloseTo(0);
		expect(r?.dy).toBeCloseTo(0);
	});

	it("pinching the fingers together gives a scale below 1", () => {
		const g = createGestures();
		g.bajar(1, 50, 50);
		g.bajar(2, 150, 50);
		g.mover(2, 100, 50);
		expect(g.tomar()?.escala).toBeCloseTo(50 / 100);
	});

	it("when the second finger goes down there is no jump: it measures again", () => {
		const g = createGestures();
		g.bajar(1, 100, 100);
		g.mover(1, 120, 100);
		g.tomar();
		g.bajar(2, 220, 100);
		// Nothing has moved since the second one went down.
		expect(g.tomar()).toEqual({ dx: 0, dy: 0, escala: 1 });
	});

	it("when one finger is lifted, the remaining one carries on without a jump", () => {
		const g = createGestures();
		g.bajar(1, 100, 100);
		g.bajar(2, 200, 100);
		g.subir(1);
		expect(g.cantidad()).toBe(1);
		// The center went from 150 to 200, but that does not count as a drag.
		g.mover(2, 205, 100);
		expect(g.tomar()).toEqual({ dx: 5, dy: 0, escala: 1 });
	});

	it("an unknown finger does nothing", () => {
		const g = createGestures();
		g.mover(7, 1, 1);
		expect(g.tomar()).toBeNull();
		g.bajar(1, 0, 0);
		g.subir(1);
		g.mover(1, 5, 5);
		expect(g.tomar()).toBeNull();
		expect(g.cantidad()).toBe(0);
	});

	it("a third finger moves nothing", () => {
		const g = createGestures();
		g.bajar(1, 100, 100);
		g.bajar(2, 200, 100);
		g.bajar(3, 0, 0);
		g.mover(3, 50, 50);
		expect(g.tomar()).toEqual({ dx: 0, dy: 0, escala: 1 });
	});
});

describe("gestureChange", () => {
	it("the drag is in fractions of the card", () => {
		const c = gestureChange({ dx: 20, dy: -44, escala: 1 }, { w: 200, h: 440 }, 1.5);
		expect(c).toEqual({ dx: 0.1, dy: -0.1 });
	});

	it("the pinch adds to the zoom in proportion to the current one", () => {
		const c = gestureChange({ dx: 0, dy: 0, escala: 1.2 }, { w: 200, h: 300 }, 2);
		expect(c.zoom).toBeCloseTo(0.4);
		const d = gestureChange({ dx: 0, dy: 0, escala: 0.5 }, { w: 200, h: 300 }, 2);
		expect(d.zoom).toBeCloseTo(-1);
	});

	it("a zero-size frame does not divide by zero", () => {
		const c = gestureChange({ dx: 3, dy: 3, escala: 1 }, { w: 0, h: 0 }, 1);
		expect(Number.isFinite(c.dx)).toBe(true);
	});
});
