import { beforeEach, describe, expect, it } from "vitest";
import {
	CARD_MS,
	CURSOR_MS,
	DROP_MS,
	dropStillHolds,
	ghostCards,
	isInFlight,
	type Origin,
	originOf,
	PING_MS,
	useLive,
} from "../live-store";

const base = { tablero: 0, x: 10, y: 20 };

describe("vivo-store", () => {
	beforeEach(() => useLive.getState().limpiar());

	it("cada jugador tiene un solo fantasma, el último", () => {
		const v = useLive.getState();
		v.fantasma(1, { ...base, carta: 5 }, 100);
		v.fantasma(1, { ...base, carta: 5, x: 99 }, 120);
		expect(Object.keys(useLive.getState().fantasmas)).toEqual(["1"]);
		expect(useLive.getState().fantasmas[1]?.x).toBe(99);
	});

	it("una carta arrastrada caduca antes que un cursor quieto", () => {
		const v = useLive.getState();
		v.fantasma(1, { ...base, carta: 5 }, 0);
		v.fantasma(2, { ...base, carta: null }, 0);
		v.purgar(CARD_MS + 1);
		expect(Object.keys(useLive.getState().fantasmas)).toEqual(["2"]);
		v.purgar(CURSOR_MS + 1);
		expect(useLive.getState().fantasmas).toEqual({});
	});

	it("el aro de un aviso dura dos segundos", () => {
		const v = useLive.getState();
		v.senal(1, 7, null, 1000);
		expect(useLive.getState().senales).toHaveLength(1);
		v.purgar(1000 + PING_MS - 1);
		expect(useLive.getState().senales).toHaveLength(1);
		v.purgar(1000 + PING_MS + 1);
		expect(useLive.getState().senales).toHaveLength(0);
	});

	it("purgar sin nada que quitar no cambia el estado (no repinta)", () => {
		const v = useLive.getState();
		v.fantasma(1, { ...base, carta: null }, 0);
		const before = useLive.getState().fantasmas;
		v.purgar(10);
		expect(useLive.getState().fantasmas).toBe(before);
	});

	describe("lo que está en vuelo", () => {
		const placement = (x: number): Origin => ({ zona: "campo", x, y: 0 });

		it("una carta que otro arrastra (la primera o las de más) está en vuelo", () => {
			useLive.getState().fantasma(1, { ...base, carta: 5, mas: [6, 7] }, 0);
			const s = useLive.getState();
			expect(ghostCards(s.fantasmas[1])).toEqual([5, 6, 7]);
			for (const id of [5, 6, 7]) expect(isInFlight(s, id, () => placement(0))).toBe(true);
			expect(isInFlight(s, 8, () => placement(0))).toBe(false);
		});

		it("al soltar se sigue ocultando en su sitio de antes, y deja de estarlo al moverse", () => {
			const v = useLive.getState();
			v.fantasma(1, { ...base, carta: 5, mas: [6] }, 0, { 5: placement(1), 6: placement(2) });
			// Suelta: solo queda el cursor.
			v.fantasma(1, { ...base, carta: null }, 50);
			const s = useLive.getState();
			expect(isInFlight(s, 5, () => placement(1))).toBe(true);
			expect(isInFlight(s, 6, () => placement(2))).toBe(true);
			// Llegó el movimiento: ya está en otro sitio.
			expect(isInFlight(s, 5, () => placement(900))).toBe(false);
		});

		it("lo soltado caduca si el movimiento no llega", () => {
			const v = useLive.getState();
			v.fantasma(1, { ...base, carta: 5 }, 0, { 5: placement(1) });
			v.fantasma(1, { ...base, carta: null }, 10);
			v.purgar(10 + DROP_MS - 1);
			expect(isInFlight(useLive.getState(), 5, () => placement(1))).toBe(true);
			v.purgar(10 + DROP_MS + 1);
			expect(isInFlight(useLive.getState(), 5, () => placement(1))).toBe(false);
		});

		it("mis cartas recién soltadas también se ocultan hasta que se muevan", () => {
			const v = useLive.getState();
			v.soltar({ 3: placement(4) }, 0);
			expect(isInFlight(useLive.getState(), 3, () => placement(4))).toBe(true);
			expect(isInFlight(useLive.getState(), 3, () => placement(5))).toBe(false);
		});

		it("el sitio de antes es el de la primera vez que se la ve arrastrar", () => {
			const v = useLive.getState();
			v.fantasma(1, { ...base, carta: 5 }, 0, { 5: placement(1) });
			v.fantasma(1, { ...base, carta: 5, x: 50 }, 20, { 5: placement(50) });
			expect(useLive.getState().fantasmas[1].origenes[5]).toEqual(placement(1));
		});

		it("lo que suelta otro recuerda dónde lo soltó para pintarlo ahí hasta que llegue", () => {
			const v = useLive.getState();
			const c = { zona: "campo", pos: { x: 1, y: 0 } };
			v.fantasma(1, { tablero: 2, carta: 5, x: 700, y: 300 }, 0, { 5: originOf(c) });
			v.fantasma(1, { tablero: 2, carta: null, x: 710, y: 310 }, 40);
			const dropped = useLive.getState().soltadas[5];
			expect(dropped.donde).toEqual({ tablero: 2, x: 700, y: 300 });
			expect(dropStillHolds(dropped, c)).toBe(true);
			expect(dropStillHolds(dropped, { zona: "campo", pos: { x: 9, y: 9 } })).toBe(false);
		});
	});
});
