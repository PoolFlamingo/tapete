import { describe, expect, it } from "vitest";
import type { CardSummary } from "@/bindings/CardSummary";
import type { RecognizedCard } from "@/bindings/RecognizedCard";
import {
	changeQuantity,
	chooseCard,
	chosenCard,
	failItem,
	isReading,
	itemOptions,
	itemsToAdd,
	removeEntries,
	resolveItem,
	startItem,
	total,
} from "../logic";

function makeCard(id: string, name = "Lightning Bolt"): CardSummary {
	return {
		id,
		name,
		printedName: null,
		lang: "en",
		set: "m10",
		setName: "Magic 2010",
		collectorNumber: "146",
		thumb: null,
		highres: true,
		imageStatus: null,
		isDfc: false,
		typeLine: "Instant",
	};
}

function makeRecognized(
	best: string | null,
	printings: string[],
	candidates: string[] = [],
): RecognizedCard {
	return {
		esquinas: null,
		miniatura: "",
		lectura: [],
		candidatas: candidates.map((id) => makeCard(id, "Otra")),
		mejor: best,
		confianza: best ? "exact" : "none",
		impresiones: printings.map((id) => ({ carta: makeCard(id), distancia: null })),
		por: best ? "pie" : "nada",
	};
}

describe("la bandeja de identificar por foto", () => {
	it("una foto pasa de leyendo a lista con la carta propuesta", () => {
		let v = startItem([], "f1", "foto.jpg");
		expect(isReading(v)).toBe(true);
		v = resolveItem(v, "f1", makeRecognized("a", ["a", "b"]));
		expect(isReading(v)).toBe(false);
		expect(v).toHaveLength(1);
		expect(v[0].nombre).toBe("foto.jpg");
		expect(chosenCard(v[0])?.id).toBe("a");
		expect(total(v)).toBe(1);
	});

	it("la misma carta dos veces suma copias en vez de repetirse", () => {
		let v = startItem([], "f1");
		v = resolveItem(v, "f1", makeRecognized("a", ["a"]));
		v = startItem(v, "f2");
		v = resolveItem(v, "f2", makeRecognized("a", ["a"]));
		expect(v).toHaveLength(1);
		expect(v[0].cantidad).toBe(2);
		// Lo que llega del escáner en vivo, sin haber empezado antes.
		v = resolveItem(v, "vivo-1", makeRecognized("b", ["b"]));
		expect(v.map((i) => i.clave)).toEqual(["f1", "vivo-1"]);
		expect(total(v)).toBe(3);
	});

	it("sin propuesta no cuenta hasta que se elige una carta", () => {
		let v = resolveItem([], "f1", makeRecognized(null, [], ["x", "y"]));
		expect(total(v)).toBe(0);
		expect(itemOptions(v[0]).map((c) => c.id)).toEqual(["x", "y"]);
		v = chooseCard(v, "f1", "y");
		expect(itemsToAdd(v).map((x) => x.carta.id)).toEqual(["y"]);
	});

	it("las opciones son las impresiones y luego los otros nombres, sin repetir", () => {
		const v = resolveItem([], "f1", makeRecognized("a", ["a", "b"], ["b", "c"]));
		expect(itemOptions(v[0]).map((c) => c.id)).toEqual(["a", "b", "c"]);
	});

	it("la cantidad se queda entre 1 y 99", () => {
		let v = resolveItem([], "f1", makeRecognized("a", ["a"]));
		v = changeQuantity(v, "f1", 0);
		expect(v[0].cantidad).toBe(1);
		v = changeQuantity(v, "f1", 250);
		expect(v[0].cantidad).toBe(99);
	});

	it("una foto que falla no cuenta y se puede quitar", () => {
		let v = startItem([], "f1");
		v = failItem(v, "f1", { code: "Image" });
		expect(v[0].estado).toBe("fallo");
		expect(total(v)).toBe(0);
		expect(removeEntries(v, "f1")).toEqual([]);
	});
});
