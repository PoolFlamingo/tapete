import { beforeEach, describe, expect, it } from "vitest";
import type { Event } from "@/bindings/Event";
import type { TableView } from "@/bindings/TableView";
import type { ViewPatch } from "@/bindings/ViewPatch";
import { fromView, useTable, withPatch } from "@/stores/table-store";
import datos from "./fixtures/mesa-parches.json";

// Una partida de ejemplo jugada en Rust (`crates/mesa/tests/fixtures.rs`):
// la primera vista, los parches de 60 acciones y la vista final.
const {
	inicial: initial,
	parches: patches,
	final,
} = datos as unknown as {
	inicial: TableView;
	parches: ViewPatch[];
	final: TableView;
};

const eventName = (seq: number): Event => ({
	seq,
	actor: { tipo: "mesa" },
	tMs: 0,
	cambio: { tipo: "accion", accion: { que: "barajar" } },
});

describe("mesa-store", () => {
	beforeEach(() => useTable.getState().cerrar());

	it("los parches sobre la primera vista dan la vista final", () => {
		let m = fromView(initial);
		for (const p of patches) {
			const nextNumber = withPatch(m, p);
			expect(nextNumber).not.toBeNull();
			if (nextNumber) m = nextNumber;
		}
		expect(m).toEqual(fromView(final));
	});

	it("un salto de versión pide la vista entera", () => {
		const m = fromView(initial);
		const p = patches[1];
		expect(withPatch(m, p)).toBeNull();
		useTable.getState().recibirVista(initial);
		expect(useTable.getState().recibirParche(p, eventName(p.version))).toBe(false);
		expect(useTable.getState().recibirParche(patches[0], eventName(patches[0].version))).toBe(true);
		expect(useTable.getState().registro).toHaveLength(1);
	});

	it("la vista con registro (deshacer, reiniciar) reemplaza el registro", () => {
		useTable.getState().recibirVista(initial);
		useTable.getState().recibirParche(patches[0], eventName(1));
		expect(useTable.getState().registro).toHaveLength(1);
		// Sin registro (un salto de versión) se queda el que había.
		useTable.getState().recibirVista(initial);
		expect(useTable.getState().registro).toHaveLength(1);
		useTable.getState().recibirVista(initial, []);
		expect(useTable.getState().registro).toHaveLength(0);
	});

	it("una carta que no se tocó sigue siendo el mismo objeto", () => {
		const m = fromView(initial);
		const p = patches[0];
		const nextNumber = withPatch(m, p);
		const touched = new Set([...p.cartas.map((c) => c.id), ...p.quitadas]);
		const untouched = Object.keys(m.cartas)
			.map(Number)
			.find((id) => !touched.has(id));
		if (untouched !== undefined && nextNumber) {
			expect(nextNumber.cartas[untouched]).toBe(m.cartas[untouched]);
		}
	});

	it("la selección pierde las cartas que desaparecen", () => {
		useTable.getState().recibirVista(initial);
		const p = patches.find((x) => x.quitadas.length > 0 && x.version === initial.version + 1);
		if (!p) return;
		useTable.getState().seleccionar([p.quitadas[0]]);
		useTable.getState().recibirParche(p, eventName(p.version));
		expect(useTable.getState().seleccion).toEqual([]);
	});
});
