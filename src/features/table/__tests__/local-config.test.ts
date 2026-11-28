import { describe, expect, it } from "vitest";
import {
	applyOrder,
	buildConfig,
	DEFAULT_LOCAL_SETTINGS,
	type LocalSeat,
	type LocalSettings,
	orderAfterMove,
	randomOrder,
	settingsAfterRemove,
	settingsAfterReorder,
	teamsProblem,
	variantsFrom,
} from "../local-config";

const seat = (i: number, team: number | null = null): LocalSeat => ({
	nombre: ` J${i} `,
	deckId: `d${i}`,
	equipo: team,
});
const name = (n: number) => `Equipo ${n}`;

describe("construirConfig", () => {
	it("sin equipos no manda ninguno", () => {
		const c = buildConfig([seat(1), seat(2, 0)], DEFAULT_LOCAL_SETTINGS, name);
		expect(c.variantes.equipos).toEqual({ tipo: "ninguno" });
		expect(c.equipos).toEqual([]);
		// Aunque el asiento tuviera un equipo apuntado, sin el modo no cuenta.
		expect(c.jugadores.every((j) => j.equipo === undefined)).toBe(true);
		expect(c.jugadores[0].nombre).toBe("J1");
		expect(c.opciones?.vidaInicial).toBe(40);
	});

	it("por equipos: crea solo los que tienen gente y los reparte", () => {
		const seats = [seat(1, 0), seat(2, 0), seat(3, 2), seat(4, 2), seat(5)];
		const c = buildConfig(
			seats,
			{ ...DEFAULT_LOCAL_SETTINGS, modo: "equipos", fuegoAmigo: true },
			name,
		);
		expect(c.variantes.equipos).toEqual({ tipo: "equipos", fuegoAmigo: true });
		expect(c.equipos.map((e) => [e.id, e.nombre])).toEqual([
			[0, "Equipo 1"],
			[2, "Equipo 3"],
		]);
		expect(c.equipos.every((e) => e.vidaCompartida === null)).toBe(true);
		expect(c.jugadores.map((j) => j.equipo)).toEqual([0, 0, 2, 2, undefined]);
	});

	it("con vida compartida, cada equipo lleva la vida inicial", () => {
		const c = buildConfig(
			[seat(1, 0), seat(2, 0), seat(3, 1), seat(4, 1)],
			{ ...DEFAULT_LOCAL_SETTINGS, formato: "libre", modo: "equipos", vidaCompartida: true },
			name,
		);
		expect(c.opciones?.vidaInicial).toBe(20);
		expect(c.equipos.map((e) => e.vidaCompartida)).toEqual([20, 20]);
	});

	it("Dos Cabezas: 30 de vida y los equipos los monta el motor", () => {
		const c = buildConfig(
			[seat(1), seat(2), seat(3), seat(4)],
			{ ...DEFAULT_LOCAL_SETTINGS, modo: "dosCabezas" },
			name,
		);
		expect(c.variantes.equipos).toEqual({ tipo: "dosCabezas" });
		expect(c.opciones?.vidaInicial).toBe(30);
		expect(c.equipos).toEqual([]);
	});

	it("cada jugador recibe su color por orden", () => {
		const c = buildConfig([seat(1), seat(2), seat(3)], DEFAULT_LOCAL_SETTINGS, name);
		expect(new Set(c.jugadores.map((j) => j.color)).size).toBe(3);
	});
});

describe("problemaDeEquipos", () => {
	it("sin equipos no hay problema", () => {
		expect(teamsProblem([seat(1), seat(2)], "ninguno")).toBeNull();
	});
	it("por equipos hace falta uno con dos o más", () => {
		expect(teamsProblem([seat(1, 0), seat(2, 1)], "equipos")).toBe("sinCompaneros");
		expect(teamsProblem([seat(1), seat(2)], "equipos")).toBe("sinCompaneros");
		expect(teamsProblem([seat(1, 0), seat(2, 0), seat(3)], "equipos")).toBeNull();
	});
	it("Dos Cabezas pide un número par desde cuatro", () => {
		const n = (k: number) => Array.from({ length: k }, (_, i) => seat(i));
		expect(teamsProblem(n(2), "dosCabezas")).toBe("dosCabezasPares");
		expect(teamsProblem(n(5), "dosCabezas")).toBe("dosCabezasPares");
		expect(teamsProblem(n(4), "dosCabezas")).toBeNull();
		expect(teamsProblem(n(10), "dosCabezas")).toBeNull();
	});
});

describe("Archenemy y Planechase", () => {
	const four = [seat(1), seat(2), seat(3), seat(4)];

	it("un archienemigo contra todos: los demás son un equipo sin fuego amigo", () => {
		const c = buildConfig(
			four,
			{ ...DEFAULT_LOCAL_SETTINGS, modo: "archienemigo", archienemigo: 2, fuegoAmigo: true },
			name,
			"Héroes",
		);
		expect(c.variantes.archenemy).toBe(2);
		// El fuego amigo del modo «por equipos» no cuenta aquí.
		expect(c.variantes.equipos).toEqual({ tipo: "equipos", fuegoAmigo: false });
		expect(c.equipos).toHaveLength(1);
		expect(c.equipos[0].nombre).toBe("Héroes");
		expect(c.jugadores.map((j) => j.equipo)).toEqual([0, 0, undefined, 0]);
	});

	it("el asiento del archienemigo se queda dentro de los que hay", () => {
		const c = buildConfig(
			[seat(1), seat(2)],
			{ ...DEFAULT_LOCAL_SETTINGS, modo: "archienemigo", archienemigo: 7 },
			name,
		);
		expect(c.variantes.archenemy).toBe(1);
	});

	it("fuera del modo, no hay archienemigo", () => {
		const c = buildConfig(four, { ...DEFAULT_LOCAL_SETTINGS, archienemigo: 3 }, name);
		expect(c.variantes.archenemy).toBeNull();
	});

	it("Planechase se enciende solo y vale con cualquier modo", () => {
		expect(buildConfig(four, DEFAULT_LOCAL_SETTINGS, name).variantes.planechase).toBe(false);
		for (const mode of ["ninguno", "equipos", "dosCabezas", "archienemigo"] as const) {
			const c = buildConfig(
				four,
				{ ...DEFAULT_LOCAL_SETTINGS, modo: mode, planechase: true },
				name,
			);
			expect(c.variantes.planechase).toBe(true);
		}
	});

	it("Dos Cabezas empieza con 30 vidas", () => {
		const c = buildConfig(four, { ...DEFAULT_LOCAL_SETTINGS, modo: "dosCabezas" }, name);
		expect(c.opciones?.vidaInicial).toBe(30);
	});
});

describe("orden de los asientos", () => {
	it("mover un asiento lo lleva a su sitio y deja los demás en orden", () => {
		expect(orderAfterMove(4, 0, 2)).toEqual([1, 2, 0, 3]);
		expect(orderAfterMove(4, 3, 0)).toEqual([3, 0, 1, 2]);
		expect(orderAfterMove(4, 1, 1)).toEqual([0, 1, 2, 3]);
	});

	it("mover con índices fuera de rango no rompe nada", () => {
		expect(orderAfterMove(3, 7, 0)).toEqual([0, 1, 2]);
		expect(orderAfterMove(3, 0, 99)).toEqual([1, 2, 0]);
		expect(orderAfterMove(3, 2, -4)).toEqual([2, 0, 1]);
	});

	it("al azar es una permutación y depende del azar que se le da", () => {
		for (const n of [1, 2, 5, 10]) {
			const o = randomOrder(n);
			expect([...o].sort((a, b) => a - b)).toEqual(Array.from({ length: n }, (_, i) => i));
		}
		expect(randomOrder(4, () => 0)).toEqual([1, 2, 3, 0]);
		expect(randomOrder(4, () => 0.999)).toEqual([0, 1, 2, 3]);
	});

	it("aplica el orden a una lista", () => {
		expect(applyOrder(["a", "b", "c"], [2, 0, 1])).toEqual(["c", "a", "b"]);
	});

	const base: LocalSettings = { ...DEFAULT_LOCAL_SETTINGS, primero: 0, archienemigo: 2 };

	it("el primero y el archienemigo siguen siendo los mismos jugadores", () => {
		// El jugador de la posición 0 pasa a la 2, y los otros suben una.
		const a = settingsAfterReorder(base, orderAfterMove(4, 0, 2));
		expect(a.primero).toBe(2);
		expect(a.archienemigo).toBe(1);
	});

	it("sin primero elegido sigue sorteándose", () => {
		expect(settingsAfterReorder({ ...base, primero: null }, [1, 0, 2, 3]).primero).toBeNull();
	});

	it("quitar un asiento recoloca o borra lo que apuntaba a él", () => {
		expect(settingsAfterRemove(base, 1)).toMatchObject({ primero: 0, archienemigo: 1 });
		expect(settingsAfterRemove(base, 0)).toMatchObject({ primero: null, archienemigo: 1 });
		expect(settingsAfterRemove(base, 2)).toMatchObject({ primero: 0, archienemigo: 0 });
	});

	it("el primero va en la configuración, y solo si existe", () => {
		const two = [seat(1), seat(2)];
		expect(buildConfig(two, { ...DEFAULT_LOCAL_SETTINGS, primero: 1 }, name).primero).toBe(1);
		expect(
			buildConfig(two, { ...DEFAULT_LOCAL_SETTINGS, primero: null }, name).primero,
		).toBeUndefined();
		expect(
			buildConfig(two, { ...DEFAULT_LOCAL_SETTINGS, primero: 5 }, name).primero,
		).toBeUndefined();
	});
});

describe("la mano de los compañeros", () => {
	it("de fábrica se ven; apagado, la mano de equipo es privada", () => {
		expect(variantsFrom(DEFAULT_LOCAL_SETTINGS).manoPrivadaEnEquipo).toBe(false);
		expect(
			variantsFrom({ ...DEFAULT_LOCAL_SETTINGS, manoDelCompanero: false }).manoPrivadaEnEquipo,
		).toBe(true);
	});
});

describe("subir y bajar un asiento con los botones", () => {
	it("mueve un puesto y no se sale por los bordes", async () => {
		const { orderAfterShift } = await import("../local-config");
		expect(orderAfterShift(4, 2, -1)).toEqual([0, 2, 1, 3]);
		expect(orderAfterShift(4, 1, 1)).toEqual([0, 2, 1, 3]);
		expect(orderAfterShift(4, 0, -1)).toBeNull();
		expect(orderAfterShift(4, 3, 1)).toBeNull();
		expect(orderAfterShift(4, 9, -1)).toBeNull();
	});

	it("en una sala, el anfitrión se queda el primero", async () => {
		const { orderAfterShift } = await import("../local-config");
		// Subir al asiento 1 lo pondría antes que el anfitrión (asiento 0).
		expect(orderAfterShift(4, 1, -1, 1)).toBeNull();
		expect(orderAfterShift(4, 2, -1, 1)).toEqual([0, 2, 1, 3]);
		// Y el anfitrión no se mueve.
		expect(orderAfterShift(4, 0, 1, 1)).toBeNull();
	});

	it("los botones llaman a reordenar con el orden nuevo, o están apagados", async () => {
		const { seatButtons } = await import("../seat-buttons");
		const order: number[][] = [];
		const b = seatButtons(3, 1, (o) => order.push(o));
		b.subir?.();
		b.bajar?.();
		expect(order).toEqual([
			[1, 0, 2],
			[0, 2, 1],
		]);
		const first = seatButtons(3, 0, () => {});
		expect(first.subir).toBeNull();
		expect(first.bajar).not.toBeNull();
	});
});
