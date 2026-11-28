import { describe, expect, it, vi } from "vitest";
import { createBack } from "@/lib/back";

function mount(layer = false) {
	const e = { capaAbierta: vi.fn(() => layer), cerrarCapa: vi.fn() };
	return { e, a: createBack(e) };
}

describe("createBack", () => {
	it("an open layer is closed before anything else", () => {
		const { e, a } = mount(true);
		const m = vi.fn();
		a.registrar(m);
		expect(a.atras()).toBe("capa");
		expect(e.cerrarCapa).toHaveBeenCalled();
		expect(m).not.toHaveBeenCalled();
	});

	it("the last registered goes first and removes its own when released", () => {
		const { a } = mount();
		const order: string[] = [];
		a.registrar(() => {
			order.push("a");
			return true;
		});
		const remove = a.registrar(() => {
			order.push("b");
			return true;
		});
		a.atras();
		remove();
		a.atras();
		expect(order).toEqual(["b", "a"]);
	});

	it("a handler that cannot passes to the next and then to the default one", () => {
		const { a } = mount();
		const fallback = vi.fn();
		a.fijarPorDefecto(fallback);
		a.registrar(() => false);
		expect(a.atras()).toBe("defecto");
		expect(fallback).toHaveBeenCalled();
	});

	it("with nothing, nobody", () => {
		expect(mount().a.atras()).toBe("nadie");
	});
});
