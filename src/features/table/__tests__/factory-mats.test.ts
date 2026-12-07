import { describe, expect, it } from "vitest";
import {
	DEFAULT_FACTORY_MAT,
	FACTORY_MAT_NAMES,
	FACTORY_MATS,
	hasCloth,
	matBackground,
	validMat,
} from "../factory-mats";

describe("factory mats", () => {
	it("every mat has a name and the theme one has no cloth", () => {
		for (const m of FACTORY_MATS) expect(FACTORY_MAT_NAMES[m]).toBeTruthy();
		expect(hasCloth("theme")).toBe(false);
		expect(matBackground("theme")).toBeUndefined();
	});
	it("a cloth paints a vignette", () => {
		expect(matBackground("felt")?.backgroundImage).toContain("radial-gradient");
		expect(hasCloth("felt")).toBe(true);
	});
	it("an unknown preference goes back to the factory one", () => {
		expect(validMat("marble")).toBe(DEFAULT_FACTORY_MAT);
		expect(validMat(undefined)).toBe(DEFAULT_FACTORY_MAT);
		expect(validMat("slate")).toBe("slate");
	});
});
