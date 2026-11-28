import { describe, expect, it } from "vitest";
import type { CardView } from "@/bindings/CardView";
import type { PlayerView } from "@/bindings/PlayerView";
import { EMPTY_TABLE, type Table } from "@/stores/table-store";
import { miniData, sameMiniData } from "../mini-board";
import { sameList } from "../slow-store";

const player = (id: number, part: Partial<PlayerView> = {}): PlayerView =>
	({
		id,
		nombre: `J${id}`,
		color: "#fff",
		equipo: null,
		vida: 40,
		eliminado: null,
		...part,
	}) as PlayerView;
const card = (id: number, part: Partial<CardView> = {}): CardView =>
	({
		id,
		pos: { x: 100, y: 100 },
		girada: false,
		adjuntaA: null,
		agrupadaBajo: null,
		...part,
	}) as CardView;

function table(): Pick<Table, "jugadores" | "zonas" | "cartas" | "general"> {
	return {
		jugadores: { 0: player(0), 1: player(1, { equipo: 7 }) },
		cartas: { 10: card(10), 11: card(11, { girada: true }) },
		zonas: {
			"1:campo": { zona: { tipo: "de", jugador: 1, zona: "campo" }, cartas: [10, 11], cuantas: 2 },
			"1:mano": { zona: { tipo: "de", jugador: 1, zona: "mano" }, cartas: [], cuantas: 5 },
			"1:biblioteca": {
				zona: { tipo: "de", jugador: 1, zona: "biblioteca" },
				cartas: [],
				cuantas: 60,
			},
		},
		general: {
			...(EMPTY_TABLE.general ?? {}),
			turno: { activo: 1 },
			equipos: [{ id: 7, nombre: "A", color: "#00f", vidaCompartida: 30 }],
		},
	} as unknown as Pick<Table, "jugadores" | "zonas" | "cartas" | "general">;
}

describe("miniData", () => {
	it("extracts the player's battlefield, numbers, turn and team", () => {
		const d = miniData(table(), 1);
		expect(d.j?.nombre).toBe("J1");
		expect(d.campo.map((c) => c.id)).toEqual([10, 11]);
		expect(d.mano).toBe(5);
		expect(d.biblioteca).toBe(60);
		expect(d.activo).toBe(true);
		expect(d.equipo?.vidaCompartida).toBe(30);
	});

	it("a player with nothing has everything at zero", () => {
		const d = miniData(table(), 0);
		expect(d.campo).toEqual([]);
		expect(d.mano).toBe(0);
		expect(d.activo).toBe(false);
		expect(d.equipo).toBeUndefined();
	});

	it("for graveyard, exile and command, the top card (the last one) and how many there are", () => {
		const m = table();
		m.cartas[20] = card(20);
		m.cartas[21] = card(21);
		m.cartas[30] = card(30);
		Object.assign(m.zonas, {
			"1:cementerio": {
				zona: { tipo: "de", jugador: 1, zona: "cementerio" },
				cartas: [20, 21],
				cuantas: 2,
			},
			"1:mando": { zona: { tipo: "de", jugador: 1, zona: "mando" }, cartas: [30], cuantas: 1 },
		});
		const d = miniData(m, 1);
		expect(d.cementerio.carta?.id).toBe(21);
		expect(d.cementerio.n).toBe(2);
		expect(d.mando.carta?.id).toBe(30);
		expect(d.exilio).toEqual({ carta: null, n: 0 });
	});

	it("ignores battlefield cards that are not on the table", () => {
		const m = table();
		delete m.cartas[11];
		expect(miniData(m, 1).campo.map((c) => c.id)).toEqual([10]);
	});
});

describe("sameMiniData", () => {
	it("the same thing read twice does not repaint", () => {
		const m = table();
		expect(sameMiniData(miniData(m, 1), miniData(m, 1))).toBe(true);
	});

	it("repaints if a battlefield card, the life or a zone count changes", () => {
		const m = table();
		const before = miniData(m, 1);
		const withCard = { ...m, cartas: { ...m.cartas, 10: card(10, { girada: true }) } };
		expect(sameMiniData(before, miniData(withCard, 1))).toBe(false);
		const withLife = { ...m, jugadores: { ...m.jugadores, 1: player(1, { vida: 39, equipo: 7 }) } };
		expect(sameMiniData(before, miniData(withLife, 1))).toBe(false);
		const withHand = {
			...m,
			zonas: { ...m.zonas, "1:mano": { ...m.zonas["1:mano"], cuantas: 6 } },
		};
		expect(sameMiniData(before, miniData(withHand, 1))).toBe(false);
	});

	it("does not repaint for what changes elsewhere on the table", () => {
		const m = table();
		const before = miniData(m, 1);
		const other = { ...m, cartas: { ...m.cartas, 99: card(99) } };
		expect(sameMiniData(before, miniData(other, 1))).toBe(true);
	});
});

describe("sameList", () => {
	it("compares by identity element by element", () => {
		const a = {};
		expect(sameList([a], [a])).toBe(true);
		expect(sameList([a], [{}])).toBe(false);
		expect(sameList([a], [a, a])).toBe(false);
	});
});

describe("the hand in the miniature", () => {
	it("counts the visible cards (a teammate's hand) apart from the total", () => {
		const m = table();
		m.zonas["1:mano"] = {
			zona: { tipo: "de", jugador: 1, zona: "mano" },
			cartas: [10],
			cuantas: 5,
		} as (typeof m.zonas)[string];
		const d = miniData(m, 1);
		expect(d.mano).toBe(5);
		expect(d.manoVista.map((c) => c.id)).toEqual([10]);
	});

	it("of an opponent's hand it only knows how many: all card backs", () => {
		const d = miniData(table(), 1);
		expect(d.mano).toBe(5);
		expect(d.manoVista).toEqual([]);
	});

	it("two reads with different visible cards are not equal", () => {
		const a = miniData(table(), 1);
		const m = table();
		m.zonas["1:mano"] = {
			zona: { tipo: "de", jugador: 1, zona: "mano" },
			cartas: [10],
			cuantas: 5,
		} as (typeof m.zonas)[string];
		expect(sameMiniData(a, miniData(m, 1))).toBe(false);
	});
});
