import { describe, expect, it } from "vitest";
import { bytesOf, SAMPLES, sampleExists } from "../samples";

describe("sound samples", () => {
	it("every sample that is requested has its file", () => {
		for (const [group, names] of Object.entries(SAMPLES)) {
			for (const n of names) expect(sampleExists(n), `${group}: ${n}`).toBe(true);
		}
	});
	it("decodes a base64 data URL", () => {
		const bytes = new Uint8Array(bytesOf("data:audio/wav;base64,UklGRg=="));
		expect([...bytes]).toEqual([0x52, 0x49, 0x46, 0x46]);
	});
});
