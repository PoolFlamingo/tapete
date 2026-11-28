import { describe, expect, it } from "vitest";
import { bytesOf, SAMPLES, sampleExists } from "../samples";

describe("muestras de sonido", () => {
	it("cada muestra que se pide tiene su fichero", () => {
		for (const [group, names] of Object.entries(SAMPLES)) {
			for (const n of names) expect(sampleExists(n), `${group}: ${n}`).toBe(true);
		}
	});
	it("decodifica un data URL en base64", () => {
		const bytes = new Uint8Array(bytesOf("data:audio/wav;base64,UklGRg=="));
		expect([...bytes]).toEqual([0x52, 0x49, 0x46, 0x46]);
	});
});
