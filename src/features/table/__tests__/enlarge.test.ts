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

describe("reading a card enlarged", () => {
	afterEach(() => useTable.setState({ over: null }));

	it("mouse and pen have «hover»; a finger does not", () => {
		expect(hasHover("mouse")).toBe(true);
		expect(hasHover("pen")).toBe(true);
		expect(hasHover("touch")).toBe(false);
	});

	it("with the mouse, entering sets it and leaving removes it (only if it is still that one)", () => {
		expect(hoverAfter(null, 5, "enter", "mouse")).toBe(5);
		expect(hoverAfter(5, 5, "leave", "mouse")).toBeNull();
		// Already moved to another one: leaving the first does not remove it.
		expect(hoverAfter(7, 5, "leave", "mouse")).toBeUndefined();
		// A click changes nothing.
		expect(hoverAfter(null, 5, "tap", "mouse")).toBeUndefined();
	});

	it("with a finger only the tap counts; entering and leaving (finger down and up) do not", () => {
		expect(hoverAfter(null, 5, "enter", "touch")).toBeUndefined();
		expect(hoverAfter(5, 5, "leave", "touch")).toBeUndefined();
		expect(hoverAfter(null, 5, "tap", "touch")).toBe(5);
		// Tapping another one changes it; tapping the same one keeps it.
		expect(hoverAfter(5, 8, "tap", "touch")).toBe(8);
		expect(hoverAfter(5, 5, "tap", "touch")).toBe(5);
	});

	it("the handlers write to the store", () => {
		const m = enlargeHandlers(3);
		m.onPointerEnter(enlargeEvent("mouse"));
		expect(useTable.getState().over).toBe(3);
		m.onPointerLeave(enlargeEvent("mouse"));
		expect(useTable.getState().over).toBeNull();
		m.onPointerEnter(enlargeEvent("touch"));
		m.onPointerUp(enlargeEvent("touch"));
		expect(useTable.getState().over).toBe(3);
		m.onPointerLeave(enlargeEvent("touch"));
		expect(useTable.getState().over).toBe(3);
	});

	it("without its own tap, lifting the finger does not read it (the card gesture does that)", () => {
		const m = enlargeHandlers(3, false);
		m.onPointerUp(enlargeEvent("touch"));
		expect(useTable.getState().over).toBeNull();
		expect(m["data-enlargeable"]).toBe("");
	});
});

describe("the width of the large view", () => {
	it("the one from Settings if it fits top to bottom; otherwise, the one that fits", () => {
		expect(enlargedWidth(320, 1080)).toBe(320);
		// A phone in landscape: 411 high.
		expect(enlargedWidth(320, 411)).toBe(248);
		// With the status panel underneath, less.
		expect(enlargedWidth(320, 411, 120)).toBe(162);
		expect(enlargedWidth(320, 100)).toBe(120);
	});
});

describe("the enlarged card on a phone", () => {
	const inner = (
		r: { width: number; height: number },
		w: number,
		h: number,
		faces: number,
		horizontal: boolean,
	) => {
		expect(Math.abs(r.height / r.width - 88 / 63)).toBeLessThan(0.02);
		if (horizontal) {
			expect(r.height).toBeLessThanOrEqual(h - 16);
			expect(faces * r.width + (faces - 1) * 8 + 48 + 16).toBeLessThanOrEqual(w);
		} else {
			expect(faces * r.width + (faces - 1) * 8).toBeLessThanOrEqual(w - 16);
			expect(r.height + 48 + 16).toBeLessThanOrEqual(h);
		}
	};

	it("sideways it takes the full height and leaves room for the X beside it", () => {
		const r = mobileEnlargedSize(873, 392, true, 1, false);
		expect(r.height).toBeGreaterThan(360);
		inner(r, 873, 392, 1, true);
	});

	it("sideways, with two faces and a panel, it shrinks to fit the width", () => {
		const r = mobileEnlargedSize(640, 360, true, 2, true);
		inner(r, 640 - 184, 360, 2, true);
	});

	it("upright it takes the width and leaves the X underneath", () => {
		const r = mobileEnlargedSize(392, 873, false, 1, true);
		expect(r.width).toBe(376);
		inner(r, 392, 873, 1, false);
		inner(mobileEnlargedSize(392, 600, false, 2, false), 392, 600, 2, false);
		// Very short: the height rules.
		const short = mobileEnlargedSize(392, 420, false, 1, true);
		expect(short.height).toBeLessThanOrEqual(420 - 16 - 48 - 120);
	});
});
