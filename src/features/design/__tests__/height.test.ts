import { describe, expect, it } from "vitest";
import { cardColumnWidth, cardHeight, isTextField, visibleHeight } from "../height";

describe("visibleHeight", () => {
	it("without the keyboard, the whole container", () => {
		expect(visibleHeight({ container: 700, top: 50, visualHeight: 914, visualTop: 0 })).toBe(700);
	});

	it("with the keyboard it is cut down to what is visible", () => {
		// The keyboard eats 330 px: the visual viewport measures 584.
		expect(visibleHeight({ container: 700, top: 50, visualHeight: 584, visualTop: 0 })).toBe(534);
	});

	it("if the visual viewport has scrolled, it counts from its top", () => {
		expect(visibleHeight({ container: 700, top: -20, visualHeight: 584, visualTop: 40 })).toBe(644);
	});

	it("never comes out negative", () => {
		expect(visibleHeight({ container: 700, top: 900, visualHeight: 300, visualTop: 0 })).toBe(0);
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
