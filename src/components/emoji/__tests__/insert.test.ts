import { describe, expect, it } from "vitest";
import { insertAtCursor } from "../insert";
import { pickerLanguage } from "../language";

describe("inserting an emoji where the cursor is", () => {
	it("in the middle, with a collapsed cursor", () => {
		expect(insertAtCursor("holamundo", 4, 4, "👋")).toEqual({ texto: "hola👋mundo", cursor: 6 });
	});
	it("replaces the selection", () => {
		expect(insertAtCursor("hola mundo", 5, 10, "🌍")).toEqual({ texto: "hola 🌍", cursor: 7 });
	});
	it("without a known cursor, at the end", () => {
		expect(insertAtCursor("hola", null, null, "!")).toEqual({ texto: "hola!", cursor: 5 });
	});
	it("out-of-range positions are clamped", () => {
		expect(insertAtCursor("ab", 9, 1, "x")).toEqual({ texto: "abx", cursor: 3 });
		expect(insertAtCursor("ab", -3, -1, "x")).toEqual({ texto: "xab", cursor: 1 });
	});
	it("if it does not fit, nothing changes (not even half an emoji)", () => {
		expect(insertAtCursor("abc", 3, 3, "👍", 4)).toBeNull();
		expect(insertAtCursor("abc", 3, 3, "👍", 5)).toEqual({ texto: "abc👍", cursor: 5 });
		// Replacing a selection frees up room.
		expect(insertAtCursor("abcd", 0, 2, "👍", 4)).toEqual({ texto: "👍cd", cursor: 2 });
	});
});

describe("the picker language", () => {
	it("the ones emoji-mart ships are used as is", () => {
		expect(pickerLanguage("es")).toBe("es");
		expect(pickerLanguage("uk")).toBe("uk");
		expect(pickerLanguage("ja")).toBe("ja");
	});
	it("both Chinese variants use its own, and Romanian, which is missing, falls back to English", () => {
		expect(pickerLanguage("zhs")).toBe("zh");
		expect(pickerLanguage("zht")).toBe("zh");
		expect(pickerLanguage("ro")).toBe("en");
	});
});
