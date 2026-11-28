import { describe, expect, it } from "vitest";
import { createKeyboardWatcher, KEYBOARD_THRESHOLD } from "@/lib/keyboard";

describe("createKeyboardWatcher", () => {
	const base = { ancho: 411, altoVentana: 900, altoVisual: 900, arriba: 0 };

	it("without a keyboard, the whole window height", () => {
		const v = createKeyboardWatcher();
		expect(v(base)).toEqual({ abierto: false, altoVisible: 900 });
	});

	it("the keyboard shrinks the viewport and the visible height is the viewport's", () => {
		const v = createKeyboardWatcher();
		v(base);
		expect(v({ ...base, altoVisual: 560 })).toEqual({ abierto: true, altoVisible: 560 });
	});

	it("when the keyboard closes everything comes back", () => {
		const v = createKeyboardWatcher();
		v(base);
		v({ ...base, altoVisual: 560 });
		expect(v(base)).toEqual({ abierto: false, altoVisible: 900 });
	});

	it("a small shrink (the address bar) is not a keyboard", () => {
		const v = createKeyboardWatcher();
		v(base);
		expect(v({ ...base, altoVisual: 900 - KEYBOARD_THRESHOLD }).abierto).toBe(false);
	});

	it("the viewport offset counts as visible height", () => {
		const v = createKeyboardWatcher();
		v(base);
		expect(v({ ...base, altoVisual: 500, arriba: 60 })).toEqual({
			abierto: true,
			altoVisible: 560,
		});
	});

	it("rotating the screen resets what was remembered", () => {
		const v = createKeyboardWatcher();
		v(base);
		// Landscape: another width and less height; it is not a keyboard.
		expect(v({ ancho: 900, altoVentana: 411, altoVisual: 411, arriba: 0 })).toEqual({
			abierto: false,
			altoVisible: 411,
		});
	});

	it("if the window itself shrinks with the keyboard, there is nothing to compensate", () => {
		const v = createKeyboardWatcher();
		v(base);
		const e = v({ ...base, altoVentana: 560, altoVisual: 560 });
		expect(e.abierto).toBe(true);
		expect(e.altoVisible).toBe(560);
	});
});
