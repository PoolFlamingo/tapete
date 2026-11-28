import { describe, expect, it } from "vitest";
import type { Action } from "@/bindings/Action";
import type { CardView } from "@/bindings/CardView";
import type { Change } from "@/bindings/Change";
import type { Event } from "@/bindings/Event";
import { ACTION_CATEGORIES, CHANGE_CATEGORIES, eventCategory } from "../event-categories";
import { eventText, PHRASES, textParts } from "../event-texts";
import { cardToStack, turnDuration } from "../log-logic";

const t = (source: string, vars?: Record<string, string | number>) =>
	source.replace(/\{(\w+)\}/g, (_, k: string) => String(vars?.[k] ?? `{${k}}`));

const ev = (seq: number, tMs: number, change: Change): Event => ({
	seq,
	tMs,
	actor: { tipo: "jugador", id: 0 },
	cambio: change,
});
const action = (seq: number, tMs: number, a: Action) => ev(seq, tMs, { tipo: "accion", accion: a });

describe("categorías y frases", () => {
	it("cada acción tiene frase y categoría (y al revés)", () => {
		expect(Object.keys(ACTION_CATEGORIES).sort()).toEqual(Object.keys(PHRASES).sort());
	});
	it("cada tipo de cambio tiene categoría o la da la acción", () => {
		expect(Object.keys(CHANGE_CATEGORIES).sort()).toEqual(
			["accion", "dados", "dadoPlanar", "monedas", "restaurar", "sparring"].sort(),
		);
	});
	it("otra partida no es «deshacer»", () => {
		expect(eventCategory(ev(1, 0, { tipo: "restaurar", deshecho: null }))).toBe("fin");
		expect(eventCategory(ev(1, 0, { tipo: "restaurar", deshecho: 3 }))).toBe("deshacer");
		expect(eventCategory(action(1, 0, { que: "robar", n: 1 }))).toBe("biblioteca");
	});
});

describe("duracionDeTurno", () => {
	const entries = [
		action(0, 1_000, { que: "mulligan" }),
		action(1, 11_000, { que: "pasarTurno" }),
		action(2, 20_000, { que: "robar", n: 1 }),
		action(3, 62_000, { que: "pasarTurno" }),
	];
	it("cuenta desde el turno anterior o desde el principio", () => {
		expect(turnDuration(entries, 1)).toBe(10_000);
		expect(turnDuration(entries, 3)).toBe(51_000);
		expect(turnDuration(entries, 2)).toBeNull();
	});
	it("sin el principio en la lista no se sabe", () => {
		expect(turnDuration(entries.slice(2, 4), 1)).toBeNull();
		expect(turnDuration(entries.slice(2, 4), 0)).toBeNull();
	});
	it("otra partida reinicia la cuenta", () => {
		const r = [
			action(5, 100, { que: "pasarTurno" }),
			ev(6, 5_000, { tipo: "restaurar", deshecho: null }),
			action(7, 9_000, { que: "pasarTurno" }),
		];
		expect(turnDuration(r, 2)).toBe(4_000);
	});
});

describe("cartaParaApilar", () => {
	const handleMove = (id: number, zone: "campo" | "mano"): Action => ({
		que: "mover",
		cartas: [id],
		a: { zona: { tipo: "de", zona: zone }, jugador: null, sitio: "arriba" } as never,
		como: null,
	});
	const onBattlefield = { zona: { tipo: "de", jugador: 0, zona: "campo" } } as CardView;
	it("solo una carta que se puso en el campo y sigue allí", () => {
		const entries = [action(1, 0, handleMove(7, "campo")), action(2, 0, handleMove(8, "mano"))];
		expect(cardToStack(entries, 0, { 7: onBattlefield, 8: onBattlefield })).toBe(7);
		expect(cardToStack(entries, 1, { 7: onBattlefield, 8: onBattlefield })).toBeNull();
		expect(cardToStack(entries, 0, {})).toBeNull();
	});
	it("solo en las últimas líneas", () => {
		const entries = Array.from({ length: 20 }, (_, i) => action(i, 0, handleMove(7, "campo")));
		expect(cardToStack(entries, 0, { 7: onBattlefield })).toBeNull();
		expect(cardToStack(entries, 19, { 7: onBattlefield })).toBe(7);
	});
});

describe("textos en piezas", () => {
	const cards = { 7: { origen: { nombre: "Sol Ring" } } } as unknown as Record<number, CardView>;
	const players = { 0: { nombre: "Ana" } } as never;
	it("el nombre de la carta sale como pieza aparte", () => {
		const e = action(1, 0, { que: "adjuntar", carta: 7, a: 3 } as never);
		const text = eventText(e, { cartas: cards, jugadores: players }, t, true);
		expect(textParts(text)).toEqual(["Ana adjunta ", { carta: 7, nombre: "Sol Ring" }]);
		expect(eventText(e, { cartas: cards, jugadores: players }, t)).toBe("Ana adjunta Sol Ring");
	});
	it("lo oculto sigue siendo «una carta»", () => {
		const e = action(1, 0, { que: "adjuntar", carta: 9, a: 3 } as never);
		expect(eventText(e, { cartas: cards, jugadores: players }, t, true)).toBe(
			"Ana adjunta una carta",
		);
	});
	it("la carta del fantasma sale como pieza aparte, junto a las de la mesa", () => {
		const e = ev(1, 0, {
			tipo: "sparring",
			reaccion: {
				id: 1,
				tipo: "contrarrestar",
				objetivo: [7],
				carta: { nombre: "Counterspell", scryfallId: "x", coste: "{U}{U}" },
				exilia: false,
				porQue: { clave: "contrarrestar", params: {} },
				base: [],
			},
		} as unknown as Change);
		const text = eventText(e, { cartas: cards, jugadores: players }, t, true);
		expect(textParts(text)).toEqual([
			"El fantasma contrarresta ",
			{ carta: 7, nombre: "Sol Ring" },
			" con ",
			{ fantasma: "Counterspell" },
		]);
		expect(eventText(e, { cartas: cards, jugadores: players }, t)).toBe(
			"El fantasma contrarresta Sol Ring con Counterspell",
		);
	});
	it("pasar el turno dice cuánto tardó", () => {
		const e = action(1, 0, { que: "pasarTurno" });
		expect(eventText(e, { cartas: cards, jugadores: players }, t, false, "00:51")).toBe(
			"Ana pasa el turno tras 00:51",
		);
	});
});
