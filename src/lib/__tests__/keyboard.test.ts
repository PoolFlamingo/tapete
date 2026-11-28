import { describe, expect, it } from "vitest";
import { createKeyboardWatcher, KEYBOARD_THRESHOLD } from "@/lib/keyboard";

describe("createKeyboardWatcher", () => {
	const base = { width: 411, windowHeight: 900, visualHeight: 900, top: 0 };

	it("without a keyboard, the whole window height", () => {
		const v = createKeyboardWatcher();
		expect(v(base)).toEqual({ isOpen: false, visibleHeight: 900 });
	});

	it("the keyboard shrinks the viewport and the visible height is the viewport's", () => {
		const v = createKeyboardWatcher();
		v(base);
		expect(v({ ...base, visualHeight: 560 })).toEqual({ isOpen: true, visibleHeight: 560 });
	});

	it("when the keyboard closes everything comes back", () => {
		const v = createKeyboardWatcher();
		v(base);
		v({ ...base, visualHeight: 560 });
		expect(v(base)).toEqual({ isOpen: false, visibleHeight: 900 });
	});

	it("a small shrink (the address bar) is not a keyboard", () => {
		const v = createKeyboardWatcher();
		v(base);
		expect(v({ ...base, visualHeight: 900 - KEYBOARD_THRESHOLD }).isOpen).toBe(false);
	});

	it("the viewport offset counts as visible height", () => {
		const v = createKeyboardWatcher();
		v(base);
		expect(v({ ...base, visualHeight: 500, top: 60 })).toEqual({
			isOpen: true,
			visibleHeight: 560,
		});
	});

	it("rotating the screen resets what was remembered", () => {
		const v = createKeyboardWatcher();
		v(base);
		// Landscape: another width and less height; it is not a keyboard.
		expect(v({ width: 900, windowHeight: 411, visualHeight: 411, top: 0 })).toEqual({
			isOpen: false,
			visibleHeight: 411,
		});
	});

	it("if the window itself shrinks with the keyboard, there is nothing to compensate", () => {
		const v = createKeyboardWatcher();
		v(base);
		const e = v({ ...base, windowHeight: 560, visualHeight: 560 });
		expect(e.isOpen).toBe(true);
		expect(e.visibleHeight).toBe(560);
	});
});
