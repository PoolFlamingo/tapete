import { describe, expect, it } from "vitest";
import { seenAgo } from "../last-seen";

const NOW = Date.parse("2026-11-10T12:00:00Z");

describe("when a friend was last seen", () => {
	it("says it in the language, rounding to the right unit", () => {
		expect(seenAgo("2026-11-10T11:59:30Z", "es-ES", NOW)).toBe("ahora");
		expect(seenAgo("2026-11-10T11:55:00Z", "es-ES", NOW)).toBe("hace 5 minutos");
		expect(seenAgo("2026-11-10T09:00:00Z", "en-US", NOW)).toBe("3 hours ago");
		expect(seenAgo("2026-11-09T12:00:00Z", "es-ES", NOW)).toBe("ayer");
	});

	it("with no date, or one that cannot be understood, nothing", () => {
		expect(seenAgo(null, "es-ES", NOW)).toBeNull();
		expect(seenAgo("cuando sea", "es-ES", NOW)).toBeNull();
	});

	it("a date in the future (clocks out of sync) is “now”", () => {
		expect(seenAgo("2026-11-10T12:05:00Z", "es-ES", NOW)).toBe("ahora");
	});
});
