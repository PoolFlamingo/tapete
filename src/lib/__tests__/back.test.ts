import { describe, expect, it, vi } from "vitest";
import { createBack } from "@/lib/back";

function mount(layer = false) {
	const e = { capaAbierta: vi.fn(() => layer), cerrarCapa: vi.fn() };
	return { e, a: createBack(e) };
}

describe("crearAtras", () => {
	it("una capa abierta se cierra antes que nada", () => {
		const { e, a } = mount(true);
		const m = vi.fn();
		a.registrar(m);
		expect(a.atras()).toBe("capa");
		expect(e.cerrarCapa).toHaveBeenCalled();
		expect(m).not.toHaveBeenCalled();
	});

	it("el último registrado va primero y quita lo suyo al soltarse", () => {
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

	it("un manejador que no puede pasa al siguiente y luego al de por defecto", () => {
		const { a } = mount();
		const fallback = vi.fn();
		a.fijarPorDefecto(fallback);
		a.registrar(() => false);
		expect(a.atras()).toBe("defecto");
		expect(fallback).toHaveBeenCalled();
	});

	it("sin nada, nadie", () => {
		expect(mount().a.atras()).toBe("nadie");
	});
});
