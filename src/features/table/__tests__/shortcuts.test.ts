import { describe, expect, it } from "vitest";
import { keyOf, SHORTCUTS, shortcutFor } from "../shortcuts";

describe("table shortcuts", () => {
	it("no key is repeated in the same context", () => {
		const seenKeys = new Set<string>();
		for (const a of SHORTCUTS) {
			const k = `${a.context}|${a.keyName}`;
			expect(seenKeys.has(k), k).toBe(false);
			seenKeys.add(k);
		}
	});

	it("an event's key is written as in the table", () => {
		expect(keyOf({ key: "T", ctrlKey: false, metaKey: false, shiftKey: false })).toBe("t");
		expect(keyOf({ key: "E", ctrlKey: false, metaKey: false, shiftKey: true })).toBe("Mayús+E");
		expect(keyOf({ key: "z", ctrlKey: true, metaKey: false, shiftKey: false })).toBe("Ctrl+z");
		expect(keyOf({ key: "Escape", ctrlKey: false, metaKey: false, shiftKey: false })).toBe(
			"Escape",
		);
	});

	it("the card beats the library and the library beats the table", () => {
		expect(shortcutFor("t", 3, false)).not.toBeNull();
		expect(shortcutFor("d", null, true)).not.toBeNull();
		expect(shortcutFor("u", null, false)).not.toBeNull();
		expect(shortcutFor("q", null, false)).toBeNull();
		expect(shortcutFor("5", null, true)).not.toBeNull();
		expect(shortcutFor("5", null, false)).toBeNull();
	});
});
