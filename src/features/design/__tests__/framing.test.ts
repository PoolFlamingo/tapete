import { describe, expect, it } from "vitest";
import type { ArtFraming } from "@/bindings/ArtFraming";
import type { CardDesign } from "@/bindings/CardDesign";
import { artGeometry, dragOnPiece, layerKey, moveFraming, unrotatedHole } from "../framing";

const neutral: ArtFraming = { zoom: 1, offsetX: 0, offsetY: 0, rotation: 0 };

describe("moveFraming", () => {
	// A 57 × 42 mm slot and a 4:3 image.
	const hole = { w: 57, h: 42, iw: 1200, ih: 900 };
	/** Where the center of the image ends up in the slot (mm). */
	const center = (f: ArtFraming) => {
		const g = artGeometry(f, hole.iw, hole.ih, hole.w, hole.h);
		const rw = (g.width / 100) * hole.w;
		const rh = (g.height / 100) * hole.h;
		return { x: (g.tx / 100) * rw + rw / 2, y: (g.ty / 100) * rh + rh / 2 };
	};

	it("the image follows the mouse 1:1, at any zoom or rotation", () => {
		for (const f of [
			{ ...neutral, zoom: 1.2 },
			{ ...neutral, zoom: 2.5, offsetX: 0.2, offsetY: -0.3 },
			{ ...neutral, zoom: 1.6, rotation: 20 },
		]) {
			// 2 mm to the right and 1 mm down.
			const g = moveFraming(f, { dx: 2 / 63, dy: 1 / 88 }, hole);
			const before = center(f);
			const after = center(g);
			expect(after.x - before.x).toBeCloseTo(2, 6);
			expect(after.y - before.y).toBeCloseTo(1, 6);
		}
	});

	it("with no slack it does not move, and never leaves [-1, 1]", () => {
		// Zoom 1 with a 4:3 image in a wider slot: nothing is left over widthwise.
		expect(moveFraming(neutral, { dx: 0.1 }, hole).offsetX).toBe(0);
		expect(moveFraming(neutral, { dy: -5 }, hole).offsetY).toBe(1);
		expect(moveFraming(neutral, { dy: 5 }, hole).offsetY).toBe(-1);
	});

	it("zoom goes from 0.1 to 3", () => {
		expect(moveFraming(neutral, { zoom: -0.5 }, hole).zoom).toBeCloseTo(0.5);
		expect(moveFraming({ ...neutral, zoom: 0.12 }, { zoom: -0.04 }, hole).zoom).toBe(0.1);
		expect(moveFraming({ ...neutral, zoom: 2.99 }, { zoom: 0.04 }, hole).zoom).toBe(3);
	});

	it("with zoom below 1 it fits whole and also follows the mouse 1:1", () => {
		const f = { ...neutral, zoom: 0.6, offsetX: 0.3 };
		const g = artGeometry(f, hole.iw, hole.ih, hole.w, hole.h);
		// Smaller than the slot on both sides.
		expect(g.width).toBeLessThan(100);
		expect(g.height).toBeLessThan(100);
		const m = moveFraming(f, { dx: 2 / 63, dy: 1 / 88 }, hole);
		expect(center(m).x - center(f).x).toBeCloseTo(2, 6);
		expect(center(m).y - center(f).y).toBeCloseTo(1, 6);
		// From -1 to 1 goes from one edge of the slot to the other (-1, flush left).
		const leftEdge = artGeometry({ ...f, offsetX: -1 }, hole.iw, hole.ih, hole.w, hole.h);
		const rightEdge = artGeometry({ ...f, offsetX: 1 }, hole.iw, hole.ih, hole.w, hole.h);
		expect(leftEdge.tx).toBeCloseTo(0, 6);
		expect(rightEdge.tx).toBeCloseTo(100 * (100 / g.width - 1), 6);
	});
});

describe("layerKey", () => {
	const d = {
		faces: [
			{
				art: { image: { blob: "b" }, source: { type: "upload" }, framing: neutral },
				texts: { es: { name: "Uno", flavor: "" }, at: { name: "One", flavor: "" } },
			},
		],
	} as unknown as CardDesign;

	it("does not change with the framing and does with everything else", () => {
		const moved = {
			...d,
			faces: d.faces.map((f) => ({
				...f,
				art: f.art ? { ...f.art, framing: { ...neutral, offsetX: 0.4, zoom: 2 } } : f.art,
			})),
		};
		expect(layerKey(moved, 0, "es")).toBe(layerKey(d, 0, "es"));
		const otherName = {
			...d,
			faces: d.faces.map((f) => ({ ...f, texts: { ...f.texts, es: { name: "Dos", flavor: "" } } })),
		};
		expect(layerKey(otherName, 0, "es")).not.toBe(layerKey(d, 0, "es"));
		expect(layerKey(d, 0, "en")).not.toBe(layerKey(d, 0, "es"));
		expect(layerKey(d, 1, "es")).not.toBe(layerKey(d, 0, "es"));
	});

	it("the other part's framing does count (it is painted into the layer)", () => {
		const twoFaced = { ...d, faces: [d.faces[0], d.faces[0]] } as CardDesign;
		const otherMoved = {
			...twoFaced,
			faces: twoFaced.faces.map((f, i) =>
				i === 0 && f.art ? { ...f, art: { ...f.art, framing: { ...neutral, offsetY: -0.9 } } } : f,
			),
		} as CardDesign;
		// Part 2's layer carries part 1's art: it changes.
		expect(layerKey(otherMoved, 1, "es")).not.toBe(layerKey(twoFaced, 1, "es"));
		// Part 1's does not: that art is the one being moved.
		expect(layerKey(otherMoved, 0, "es")).toBe(layerKey(twoFaced, 0, "es"));
	});
});

describe("artGeometry", () => {
	// A 2×1 slot and a 4×1 image: covers the height and has spare width.
	it("without rotation: centered, and the offset reaches exactly each edge", () => {
		const g = artGeometry(neutral, 4, 1, 2, 1);
		expect(g).toMatchObject({ width: 200, height: 100, tx: -25, ty: 0, rotation: 0 });
		// -1 shows the left edge; 1, the right one.
		expect(artGeometry({ ...neutral, offsetX: -1 }, 4, 1, 2, 1).tx).toBe(0);
		expect(artGeometry({ ...neutral, offsetX: 1 }, 4, 1, 2, 1).tx).toBe(-50);
		// Nothing is left over in height: it does not move.
		expect(artGeometry({ ...neutral, offsetY: 1 }, 4, 1, 2, 1).ty).toBe(0);
	});

	it("what counts is the image's aspect ratio, not its size", () => {
		const a = artGeometry({ ...neutral, zoom: 1.7, offsetX: 0.3 }, 4, 1, 2, 1);
		const b = artGeometry({ ...neutral, zoom: 1.7, offsetX: 0.3 }, 4000, 1000, 2, 1);
		expect(b.width).toBeCloseTo(a.width);
		expect(b.tx).toBeCloseTo(a.tx);
	});

	it("rotated 90°, its box covers the slot and stays centered", () => {
		const g = artGeometry({ ...neutral, rotation: 90 }, 2, 1, 2, 1);
		// Rotated, the image (4×2) takes up 2×4: it covers the 2×1 slot.
		expect(g.width).toBeCloseTo(200);
		expect(g.height).toBeCloseTo(200);
		expect(g.tx).toBeCloseTo(-25);
		expect(g.ty).toBeCloseTo(-25);
		expect(g.rotation).toBe(90);
	});
});

describe("rotated pieces", () => {
	it("the sideways slot is seen unrotated with its sides swapped", () => {
		// An 18.9 × 25.2 mm slot on the card (0.3 × 0.2864…).
		const art = [0.1, 0.5, 0.3, 25.2 / 88];
		const upright = unrotatedHole(art, 0);
		expect(upright.w).toBeCloseTo(18.9, 6);
		expect(upright.h).toBeCloseTo(25.2, 6);
		const sideways = unrotatedHole(art, 90);
		expect(sideways.w).toBeCloseTo(25.2, 6);
		expect(sideways.h).toBeCloseTo(18.9, 6);
		expect(unrotatedHole(art, -90).w).toBeCloseTo(25.2, 6);
	});

	it("rotated to the right, moving the mouse down takes it towards the start of the piece", () => {
		// 3 mm down on screen.
		const c = dragOnPiece({ dy: 3 / 88 }, 90);
		// In the piece (what is on top ends up on the right): 3 mm towards its right.
		expect((c.dx ?? 0) * 63).toBeCloseTo(3, 6);
		expect((c.dy ?? 0) * 88).toBeCloseTo(0, 6);
		// 2 mm to the right on screen: 2 mm up in the piece.
		const d = dragOnPiece({ dx: 2 / 63 }, 90);
		expect((d.dy ?? 0) * 88).toBeCloseTo(-2, 6);
	});

	it("rotated to the left, the opposite; without rotation, the same; the wheel is untouched", () => {
		const c = dragOnPiece({ dx: 2 / 63, dy: 3 / 88 }, -90);
		expect((c.dx ?? 0) * 63).toBeCloseTo(-3, 6);
		expect((c.dy ?? 0) * 88).toBeCloseTo(2, 6);
		expect(dragOnPiece({ dx: 0.1 }, 0)).toEqual({ dx: 0.1 });
		expect(dragOnPiece({ zoom: 0.04 }, 90)).toEqual({ zoom: 0.04 });
	});
});
