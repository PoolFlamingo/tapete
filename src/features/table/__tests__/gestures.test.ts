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

describe("dragging with a finger", () => {
	it("with a finger it takes moving more than 8 px; with the mouse, 5", () => {
		expect(thresholdFor("touch")).toBe(8);
		expect(thresholdFor("mouse")).toBe(5);
		expect(isDrag("touch", 7, 0)).toBe(false);
		expect(isDrag("touch", 6, 6)).toBe(true);
		expect(isDrag("mouse", 5, 0)).toBe(true);
		expect(exceedsThreshold(6, 0)).toBe(true);
		expect(exceedsThreshold(6, 0, "touch")).toBe(false);
	});
});

describe("double tap", () => {
	it("two quick taps on the same card are a double tap, and the third starts from zero", () => {
		const d = createDoubleTap(300, 30);
		expect(d.toque(1, 1000, 10, 10)).toBe(false);
		expect(d.toque(1, 1200, 14, 12)).toBe(true);
		expect(d.toque(1, 1300, 14, 12)).toBe(false);
	});
	it("another card, too late or too far do not count", () => {
		const d = createDoubleTap(300, 30);
		d.toque(1, 0, 0, 0);
		expect(d.toque(2, 100, 0, 0)).toBe(false);
		expect(d.toque(2, 600, 0, 0)).toBe(false);
		expect(d.toque(2, 700, 100, 0)).toBe(false);
		d.forget();
		expect(d.toque(2, 710, 100, 0)).toBe(false);
	});
});

describe("moving and zooming the board with two fingers", () => {
	const W = 800;
	const H = 400;
	const a = { x: 300, y: 200 };
	const b = { x: 500, y: 200 };

	it("without moving the fingers, the view does not change", () => {
		const v = twoFingerView({ view: FULL_VIEW, a, b }, { a, b }, W, H);
		expect(isFullView(v)).toBe(true);
	});

	it("spreading the fingers zooms in, around the midpoint of the fingers", () => {
		const v = twoFingerView(
			{ view: FULL_VIEW, a, b },
			{ a: { x: 200, y: 200 }, b: { x: 600, y: 200 } },
			W,
			H,
		);
		expect(v.s).toBe(2);
		// The point (400, 200) stays under the midpoint of the fingers (400, 200).
		expect(v.tx + 400 * v.s).toBeCloseTo(400);
		expect(v.ty + 200 * v.s).toBeCloseTo(200);
	});

	it("does not zoom in past the maximum or out below 1", () => {
		const near = twoFingerView(
			{ view: FULL_VIEW, a, b },
			{ a: { x: 0, y: 200 }, b: { x: 800, y: 200 } },
			W,
			H,
		);
		expect(near.s).toBe(MAX_ZOOM);
		const far = twoFingerView(
			{ view: { s: 2, tx: -100, ty: -50 }, a, b },
			{ a: { x: 395, y: 200 }, b: { x: 405, y: 200 } },
			W,
			H,
		);
		expect(far.s).toBe(1);
		expect(isFullView(far)).toBe(true);
	});

	it("moving both fingers pans the battlefield, without leaving a gap at the edges", () => {
		const base = { s: 2, tx: -400, ty: -200 };
		const v = twoFingerView(
			{ view: base, a, b },
			{ a: { x: 350, y: 220 }, b: { x: 550, y: 220 } },
			W,
			H,
		);
		expect(v.s).toBe(2);
		expect(v.tx).toBe(-350);
		expect(v.ty).toBe(-180);
		const out = twoFingerView(
			{ view: base, a, b },
			{ a: { x: 2000, y: 2000 }, b: { x: 2200, y: 2000 } },
			W,
			H,
		);
		expect(out.tx).toBe(0);
		expect(out.ty).toBe(0);
	});

	it("clampView keeps the battlefield covering the screen", () => {
		const v = clampView({ s: 2, tx: -5000, ty: 100 }, W, H);
		expect(v).toEqual({ s: 2, tx: -W, ty: 0 });
		expect(clampView({ s: 9, tx: 0, ty: 0 }, W, H).s).toBe(MAX_ZOOM);
	});

	it("the CSS transform takes what is painted with one view to how it would look with another", () => {
		expect(transformBetween(FULL_VIEW, { s: 2, tx: -100, ty: -40 })).toBe(
			"translate(-100px, -40px) scale(2)",
		);
		// From double to double shifted: no scale, only the shift.
		expect(transformBetween({ s: 2, tx: -100, ty: -40 }, { s: 2, tx: -150, ty: -40 })).toBe(
			"translate(-50px, 0px) scale(1)",
		);
	});
});

describe("the layout with zoom", () => {
	it("without zoom it is the same; with zoom, the battlefield is enlarged and the cards bigger", () => {
		const d = layoutBoard(1000, 500);
		expect(withView(d, FULL_VIEW)).toBe(d);
		const z = withView(d, { s: 2, tx: -200, ty: -50 });
		expect(z.battlefield).toEqual({
			x: -200,
			y: -50,
			w: d.battlefield.w * 2,
			h: d.battlefield.h * 2,
		});
		expect(z.visible).toEqual(d.battlefield);
		expect(z.card.w).toBe(d.card.w * 2);
		// The hand and the zones are not touched.
		expect(z.hand).toEqual(d.hand);
		expect(z.zones).toEqual(d.zones);
	});

	it("dropping on the enlarged battlefield gives the right engine position, and the hand is still the hand", () => {
		const d = layoutBoard(1000, 500);
		const z = withView(d, { s: 2, tx: -300, ty: 0 });
		// Screen point (300, 100) is (600, 100) of the enlarged battlefield: (300, 50) of the whole one.
		const destinationOf = dropDestination(z, 300, 100);
		expect(destinationOf?.zone).toEqual({ type: "owned", zone: "battlefield" });
		if (destinationOf?.position.type !== "onBattlefield")
			throw new Error("it is not part of the battlefield");
		expect(destinationOf.position.value.x).toBe(
			Math.round((600 / (d.battlefield.w * 2)) * MAX_POS),
		);
		// A point in the hand does not fall on the battlefield even if the enlarged one covers it.
		const inHand = dropDestination(z, d.hand.x + 20, d.hand.y + 20);
		expect(inHand?.zone).toMatchObject({ zone: "hand" });
	});
});

describe("the click that arrives on release after opening a menu", () => {
	it("is discarded once and normal clicks get through", () => {
		const f = createClickAfterMenuFilter();
		expect(f.click()).toBe(false);
		// Long press: finger down, the menu appears, finger up and the click arrives.
		f.download();
		f.menu();
		expect(f.click()).toBe(true);
		expect(f.click()).toBe(false);
	});
	it("another tap in between (choosing a menu option) lets its click through", () => {
		const f = createClickAfterMenuFilter();
		f.menu();
		f.download();
		expect(f.click()).toBe(false);
	});
});
