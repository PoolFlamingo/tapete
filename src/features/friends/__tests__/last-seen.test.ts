import { describe, expect, it } from "vitest";
import { seenAgo } from "../last-seen";

const NOW = Date.parse("2026-11-10T12:00:00Z");

describe("cuándo se vio a un amigo", () => {
	it("lo dice en el idioma, redondeando a la unidad que toca", () => {
		expect(seenAgo("2026-11-10T11:59:30Z", "es-ES", NOW)).toBe("ahora");
		expect(seenAgo("2026-11-10T11:55:00Z", "es-ES", NOW)).toBe("hace 5 minutos");
		expect(seenAgo("2026-11-10T09:00:00Z", "en-US", NOW)).toBe("3 hours ago");
		expect(seenAgo("2026-11-09T12:00:00Z", "es-ES", NOW)).toBe("ayer");
	});

	it("sin fecha, o con una que no se entiende, nada", () => {
		expect(seenAgo(null, "es-ES", NOW)).toBeNull();
		expect(seenAgo("cuando sea", "es-ES", NOW)).toBeNull();
	});

	it("una fecha del futuro (relojes desfasados) es «ahora»", () => {
		expect(seenAgo("2026-11-10T12:05:00Z", "es-ES", NOW)).toBe("ahora");
	});
});
