import { describe, expect, it, vi } from "vitest";
import { backOnEscape } from "../mobile-section";

describe("volverConEscape", () => {
	it("con una sección abierta, vuelve a la lista y frena el cierre del diálogo", () => {
		const goBack = vi.fn();
		const preventDefault = vi.fn();
		backOnEscape(true, goBack)({ preventDefault });
		expect(goBack).toHaveBeenCalledTimes(1);
		expect(preventDefault).toHaveBeenCalledTimes(1);
	});

	it("sin sección abierta, deja que el diálogo se cierre", () => {
		const goBack = vi.fn();
		const preventDefault = vi.fn();
		backOnEscape(false, goBack)({ preventDefault });
		expect(goBack).not.toHaveBeenCalled();
		expect(preventDefault).not.toHaveBeenCalled();
	});
});
