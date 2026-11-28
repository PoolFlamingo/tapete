import { describe, expect, it } from "vitest";
import { cornerOf, dragRect, gripAt, type Rect } from "../rectangle";

const frame = { w: 300, h: 420 };
const zone: Rect = { x: 0.2, y: 0.2, w: 0.5, h: 0.4 };

describe("gripAt", () => {
	it("a corner if the touch lands close (in px)", () => {
		// The nw corner is at (60, 84) px.
		expect(gripAt(zone, { x: 0.21, y: 0.21 }, frame, 28)).toBe("nw");
		// The se one, at (210, 252).
		expect(gripAt(zone, { x: 0.7, y: 0.6 }, frame, 28)).toBe("se");
	});

	it("inside and away from the corners moves; outside marks another", () => {
		expect(gripAt(zone, { x: 0.45, y: 0.4 }, frame, 28)).toBe("mover");
		expect(gripAt(zone, { x: 0.9, y: 0.9 }, frame, 28)).toBe("nuevo");
	});

	it("the radius rules: with a finger it grabs wider than with the mouse", () => {
		const p = { x: 0.2 + 20 / 300, y: 0.2 };
		expect(gripAt(zone, p, frame, 28)).toBe("nw");
		expect(gripAt(zone, p, frame, 10)).toBe("mover");
	});

	it("a zone with no size is always new", () => {
		expect(gripAt({ x: 0.5, y: 0.5, w: 0, h: 0 }, { x: 0.9, y: 0.9 }, frame, 4)).toBe("nuevo");
	});
});

describe("dragRect", () => {
	it("new: from the starting point to the current one, in any direction", () => {
		const r = dragRect("nuevo", zone, { x: 0.6, y: 0.7 }, { x: 0.4, y: 0.5 });
		expect(r.x).toBeCloseTo(0.4);
		expect(r.y).toBeCloseTo(0.5);
		expect(r.w).toBeCloseTo(0.2);
		expect(r.h).toBeCloseTo(0.2);
	});

	it("move: keeps the size and does not leave the card", () => {
		const r = dragRect("mover", zone, { x: 0.4, y: 0.4 }, { x: 0.9, y: 0.0 });
		expect(r.w).toBe(zone.w);
		expect(r.h).toBe(zone.h);
		expect(r.x).toBeCloseTo(0.5);
		expect(r.y).toBe(0);
	});

	it("corner: the opposite one stays put", () => {
		// Drags the se one 0.1 to the right and 0.1 down.
		const r = dragRect("se", zone, cornerOf(zone, "se"), { x: 0.8, y: 0.7 });
		expect(r.x).toBeCloseTo(0.2);
		expect(r.y).toBeCloseTo(0.2);
		expect(r.w).toBeCloseTo(0.6);
		expect(r.h).toBeCloseTo(0.5);
	});

	it("corner: what counts is how far the finger moves, not where it lands (grabbed with slack)", () => {
		const grabPoint = { x: 0.23, y: 0.23 };
		const r = dragRect("nw", zone, grabPoint, { x: 0.33, y: 0.33 });
		expect(r.x).toBeCloseTo(0.3);
		expect(r.w).toBeCloseTo(0.4);
	});

	it("corner: it can cross to the other side of the opposite one", () => {
		const r = dragRect("nw", zone, cornerOf(zone, "nw"), { x: 0.9, y: 0.9 });
		expect(r.x).toBeCloseTo(0.7);
		expect(r.w).toBeCloseTo(0.2);
		expect(r.y).toBeCloseTo(0.6);
	});

	it("corner: does not leave the card", () => {
		const r = dragRect("se", zone, cornerOf(zone, "se"), { x: 2, y: 2 });
		expect(r.x + r.w).toBeLessThanOrEqual(1);
		expect(r.y + r.h).toBeLessThanOrEqual(1);
	});
});
