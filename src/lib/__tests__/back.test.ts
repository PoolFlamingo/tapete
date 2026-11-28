import { describe, expect, it, vi } from "vitest";
import { createBack } from "@/lib/back";

function mount(layer = false) {
	const e = { openLayer: vi.fn(() => layer), closeLayer: vi.fn() };
	return { e, a: createBack(e) };
}

describe("createBack", () => {
	it("an open layer is closed before anything else", () => {
		const { e, a } = mount(true);
		const m = vi.fn();
		a.register(m);
		expect(a.back()).toBe("layer");
		expect(e.closeLayer).toHaveBeenCalled();
		expect(m).not.toHaveBeenCalled();
	});

	it("the last registered goes first and removes its own when released", () => {
		const { a } = mount();
		const order: string[] = [];
		a.register(() => {
			order.push("a");
			return true;
		});
		const remove = a.register(() => {
			order.push("b");
			return true;
		});
		a.back();
		remove();
		a.back();
		expect(order).toEqual(["b", "a"]);
	});

	it("a handler that cannot passes to the next and then to the default one", () => {
		const { a } = mount();
		const fallback = vi.fn();
		a.setDefault(fallback);
		a.register(() => false);
		expect(a.back()).toBe("default");
		expect(fallback).toHaveBeenCalled();
	});

	it("with nothing, nobody", () => {
		expect(mount().a.back()).toBe("none");
	});
});
