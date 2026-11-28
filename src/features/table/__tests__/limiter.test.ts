import { describe, expect, it } from "vitest";
import { createLimiter } from "../live/limiter";

describe("limitador de lo que se manda en vivo", () => {
	it("deja pasar 20 por segundo como mucho", () => {
		let t = 0;
		const passes = createLimiter(50, () => t);
		let n = 0;
		// Un puntero que se mueve cada milisegundo durante un segundo.
		for (t = 0; t < 1000; t++) if (passes()) n++;
		expect(n).toBe(20);
	});

	it("el primero siempre pasa y el forzado también", () => {
		let t = 100;
		const passes = createLimiter(100, () => t);
		expect(passes()).toBe(true);
		t = 110;
		expect(passes()).toBe(false);
		expect(passes(true)).toBe(true);
		// Y cuenta como el último.
		t = 150;
		expect(passes()).toBe(false);
		t = 215;
		expect(passes()).toBe(true);
	});
});
