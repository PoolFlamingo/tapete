import { describe, expect, it } from "vitest";
import type { CardView } from "@/bindings/CardView";
import { counterBonus, ptOf } from "../pt";

function card(power: string | null, changes: Partial<CardView> = {}): CardView {
	return {
		id: 1,
		zona: { tipo: "de", jugador: 0, zona: "campo" },
		dueno: 0,
		controlador: 0,
		origen: {
			cartaDeck: "",
			nombre: "Oso",
			caras: [],
			dorso: { tipo: "generica" },
			scryfallId: null,
			info: {
				tipo: "Creature",
				cmcDecimas: 20,
				coste: null,
				colores: [],
				esTierra: false,
				esCriatura: true,
				esLegendaria: false,
				fuerza: power,
				resistencia: power,
				lealtad: null,
				palabrasClave: [],
				funciones: [],
				bonoFijo: null,
				esComandante: false,
			},
		},
		dorso: { tipo: "generica" },
		cara: 0,
		girada: false,
		bocaAbajo: false,
		faseFuera: false,
		noEndereza: false,
		contadores: {},
		palabrasClave: [],
		etiquetas: [],
		pt: { otros: [0, 0], hastaFinDeTurno: [0, 0], fijo: null },
		adjuntaA: null,
		devolverA: null,
		pos: null,
		z: 0,
		resaltada: null,
		esFicha: false,
		copiaDe: null,
		cantidad: 1,
		agrupadaBajo: null,
		llegoEnRonda: 0,
		habilidad: null,
		mirada: false,
		revelada: false,
		...changes,
	};
}

describe("power and toughness counters", () => {
	it("adds any +X/+Y by its amount and skips the others", () => {
		expect(counterBonus({ "+2/+2": 2, "-0/-1": 3, "+1/+0": 1, oil: 4 })).toEqual([5, 1]);
		expect(counterBonus({ "-1/-1": 1 })).toEqual([-1, -1]);
		expect(counterBonus({ "-0/-0": 2, stun: 1 })).toEqual([0, 0]);
	});
	it("ptOf uses them", () => {
		expect(ptOf(card("1", { contadores: { "+2/+2": 1, "+0/+1": 2 } }))).toEqual({
			f: 3,
			r: 5,
			cambiada: true,
		});
	});
});

describe("power and toughness", () => {
	it("the printed one, unchanged", () => {
		expect(ptOf(card("2"))).toEqual({ f: 2, r: 2, cambiada: false });
		expect(ptOf(card(null))).toBeNull();
	});
	it("counters and rows add up; the fixed one overrides", () => {
		const c = card("2", {
			contadores: { "+1/+1": 3, "-1/-1": 1 },
			pt: { otros: [1, 0], hastaFinDeTurno: [0, 2], fijo: null },
		});
		expect(ptOf(c)).toEqual({ f: 5, r: 6, cambiada: true });
		expect(ptOf({ ...c, pt: { ...c.pt, fijo: [0, 1] } })).toEqual({ f: 0, r: 1, cambiada: true });
	});
});
