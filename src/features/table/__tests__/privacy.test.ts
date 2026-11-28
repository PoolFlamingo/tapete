import { describe, expect, it } from "vitest";
import { boardDeck, handHiddenByTurn, nextToRespond, showsIt, whoResponds } from "../privacy";

const table = (active: number, mulligan = false, seats = [0, 1]) =>
	({
		asientos: seats,
		general: { turno: { activo: active }, mulligan: mulligan ? {} : null },
	}) as never;

describe("la mano en una partida local", () => {
	it("solo se ve la de quien tiene el turno", () => {
		expect(handHiddenByTurn(table(0), 0, false)).toBe(false);
		expect(handHiddenByTurn(table(0), 1, false)).toBe(true);
	});
	it("con el mulligan en marcha, todos ven la suya", () => {
		expect(handHiddenByTurn(table(0, true), 1, false)).toBe(false);
	});
	it("en solitario o en red no se oculta", () => {
		expect(handHiddenByTurn(table(0, false, [0]), 0, false)).toBe(false);
		expect(handHiddenByTurn(table(0), 1, true)).toBe(false);
	});
});

describe("el tapete de cada tablero", () => {
	it("en local, el del deck de su asiento", () => {
		expect(boardDeck(["a", "b"], [0, 1], 1)).toBe("b");
		expect(boardDeck(["a", "b"], [0, 1], 0)).toBe("a");
	});
	it("en red, solo el propio (el de los demás llega vacío), seas anfitrión o invitado", () => {
		// El anfitrión (asiento 0).
		expect(boardDeck(["a", ""], [0, 1], 0)).toBe("a");
		expect(boardDeck(["a", ""], [0, 1], 1)).toBeNull();
		// Un invitado (asiento 1).
		expect(boardDeck(["", "b"], [0, 1], 1)).toBe("b");
		expect(boardDeck(["", "b"], [0, 1], 0)).toBeNull();
		expect(boardDeck(["", "b"], [0, 1], 5)).toBeNull();
	});
});

describe("responder fuera de tu turno", () => {
	it("la cortina destapa solo la mano de quien responde", () => {
		expect(handHiddenByTurn(table(0), 1, false, 1)).toBe(false);
		expect(handHiddenByTurn(table(0), 1, false, 0)).toBe(true);
		expect(handHiddenByTurn(table(0), 1, false, null)).toBe(true);
	});

	const together = (active: number, eliminatedIds: number[] = []) =>
		({
			asientos: [0, 1, 2, 3],
			general: { turno: { activo: active } },
			jugadores: Object.fromEntries(
				[0, 1, 2, 3].map((j) => [j, { eliminado: eliminatedIds.includes(j) ? {} : null }]),
			),
		}) as never;

	it("responden los demás, en el orden de la mesa desde el del turno", () => {
		expect(whoResponds(together(0))).toEqual([1, 2, 3]);
		expect(whoResponds(together(2))).toEqual([3, 0, 1]);
	});
	it("los eliminados no responden", () => {
		expect(whoResponds(together(0, [1, 3]))).toEqual([2]);
	});
	it("sin turno no hay quien responda", () => {
		expect(whoResponds({ asientos: [0, 1], general: null, jugadores: {} } as never)).toEqual([]);
	});
});

describe("el atajo de responder con varios jugadores", () => {
	const table4 = (me: number, active = 0) =>
		({
			yo: me,
			asientos: [0, 1, 2, 3],
			general: { turno: { activo: active } },
			jugadores: Object.fromEntries([0, 1, 2, 3].map((j) => [j, { eliminado: null }])),
		}) as never;

	it("desde el del turno va al primero que puede responder", () => {
		expect(nextToRespond(table4(0))).toBe(1);
	});
	it("de uno que responde pasa al siguiente y, tras el último, vuelve al turno", () => {
		expect(nextToRespond(table4(1))).toBe(2);
		expect(nextToRespond(table4(3))).toBe(0);
		expect(nextToRespond(table4(0, 2))).toBe(1);
		expect(nextToRespond(table4(1, 2))).toBe(2);
	});
});

describe("quién enseña o tapa una carta (como `resolver::la_ensena`)", () => {
	const m = (everyone = false) => ({ yo: 0, opciones: { todosTocanTodo: everyone } }) as never;
	const card = (zone: string, player: number, extra: Record<string, unknown> = {}) =>
		({
			zona: { tipo: "de", zona: zone, jugador: player },
			dueno: player,
			controlador: player,
			bocaAbajo: false,
			...extra,
		}) as never;
	it("la de mi mano, yo; la de la mano de otro, aunque me la enseñara, no", () => {
		expect(showsIt(m(), card("mano", 0))).toBe(true);
		expect(showsIt(m(), card("mano", 1))).toBe(false);
	});
	it("la boca abajo del campo, quien la controla", () => {
		expect(showsIt(m(), card("campo", 1, { bocaAbajo: true }))).toBe(false);
		expect(showsIt(m(), card("campo", 1, { bocaAbajo: true, controlador: 0 }))).toBe(true);
	});
	it("con «todos tocan todo», cualquiera", () => {
		expect(showsIt(m(true), card("mano", 1))).toBe(true);
	});
});
