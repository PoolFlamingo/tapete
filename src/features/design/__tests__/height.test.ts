import { describe, expect, it } from "vitest";
import { cardColumnWidth, cardHeight, isTextField, visibleHeight } from "../height";

describe("visibleHeight", () => {
	it("without the keyboard, the whole container", () => {
		expect(visibleHeight({ contenedor: 700, arriba: 50, visualAlto: 914, visualArriba: 0 })).toBe(
			700,
		);
	});

	it("with the keyboard it is cut down to what is visible", () => {
		// The keyboard eats 330 px: the visual viewport measures 584.
		expect(visibleHeight({ contenedor: 700, arriba: 50, visualAlto: 584, visualArriba: 0 })).toBe(
			534,
		);
	});

	it("if the visual viewport has scrolled, it counts from its top", () => {
		expect(visibleHeight({ contenedor: 700, arriba: -20, visualAlto: 584, visualArriba: 40 })).toBe(
			644,
		);
	});

	it("never comes out negative", () => {
		expect(visibleHeight({ contenedor: 700, arriba: 900, visualAlto: 300, visualArriba: 0 })).toBe(
			0,
		);
	});
});

describe("cardHeight", () => {
	it("the card shrinks while typing", () => {
		expect(cardHeight(700, false)).toBe(308);
		expect(cardHeight(700, true)).toBe(154);
	});
});

describe("cardColumnWidth", () => {
	it("the whole card fits at full height with its controls on the sides", () => {
		expect(cardColumnWidth(352)).toBe(252 + 96);
	});
});

describe("isTextField", () => {
	it("text fields yes; checkboxes and sliders no", () => {
		expect(isTextField({ tagName: "INPUT", type: "text" })).toBe(true);
		expect(isTextField({ tagName: "INPUT" })).toBe(true);
		expect(isTextField({ tagName: "TEXTAREA" })).toBe(true);
		expect(isTextField({ tagName: "DIV", isContentEditable: true })).toBe(true);
		expect(isTextField({ tagName: "INPUT", type: "checkbox" })).toBe(false);
		expect(isTextField({ tagName: "INPUT", type: "range" })).toBe(false);
		expect(isTextField({ tagName: "BUTTON" })).toBe(false);
	});
});
