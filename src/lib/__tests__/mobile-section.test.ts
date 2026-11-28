import { describe, expect, it, vi } from "vitest";
import { backOnEscape } from "../mobile-section";

describe("backOnEscape", () => {
	it("with a section open, goes back to the list and stops the dialog from closing", () => {
		const goBack = vi.fn();
		const preventDefault = vi.fn();
		backOnEscape(true, goBack)({ preventDefault });
		expect(goBack).toHaveBeenCalledTimes(1);
		expect(preventDefault).toHaveBeenCalledTimes(1);
	});

	it("without an open section, lets the dialog close", () => {
		const goBack = vi.fn();
		const preventDefault = vi.fn();
		backOnEscape(false, goBack)({ preventDefault });
		expect(goBack).not.toHaveBeenCalled();
		expect(preventDefault).not.toHaveBeenCalled();
	});
});
