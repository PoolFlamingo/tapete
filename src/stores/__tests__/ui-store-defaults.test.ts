import { describe, expect, it } from "vitest";
import { defaultPreviewQuality } from "../ui-store";

describe("defaultPreviewQuality", () => {
	it("on phone and tablet, the small thumbnail; on desktop, the usual one", () => {
		expect(defaultPreviewQuality(true, false)).toBe(244);
		expect(defaultPreviewQuality(false, true)).toBe(488);
		// A laptop with a touch screen is still desktop.
		expect(defaultPreviewQuality(true, true)).toBe(488);
		// A narrow desktop window, with a mouse, does not lower the quality.
		expect(defaultPreviewQuality(false, false)).toBe(488);
	});
});
