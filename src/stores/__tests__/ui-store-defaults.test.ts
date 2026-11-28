import { describe, expect, it } from "vitest";
import { defaultPreviewQuality } from "../ui-store";

describe("calidadVistaDeFabrica", () => {
	it("en móvil y tableta, la miniatura pequeña; en escritorio, la de siempre", () => {
		expect(defaultPreviewQuality(true, false)).toBe(244);
		expect(defaultPreviewQuality(false, true)).toBe(488);
		// Un portátil con pantalla táctil sigue siendo escritorio.
		expect(defaultPreviewQuality(true, true)).toBe(488);
		// Una ventana de escritorio estrecha, con ratón, no baja la calidad.
		expect(defaultPreviewQuality(false, false)).toBe(488);
	});
});
