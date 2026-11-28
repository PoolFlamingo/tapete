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

describe("buildConfig", () => {
	it("without teams sends none", () => {
		const c = buildConfig([seat(1), seat(2, 0)], DEFAULT_LOCAL_SETTINGS, name);
		expect(c.variantes.equipos).toEqual({ tipo: "ninguno" });
		expect(c.equipos).toEqual([]);
		// Even if the seat had a team noted down, without the mode it does not count.
		expect(c.jugadores.every((j) => j.equipo === undefined)).toBe(true);
		expect(c.jugadores[0].nombre).toBe("J1");
		expect(c.opciones?.vidaInicial).toBe(40);
	});

	it("by teams: creates only those with people and distributes them", () => {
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

	it("with shared life, each team gets the starting life", () => {
		const c = buildConfig(
			[seat(1, 0), seat(2, 0), seat(3, 1), seat(4, 1)],
			{ ...DEFAULT_LOCAL_SETTINGS, formato: "libre", modo: "equipos", vidaCompartida: true },
			name,
		);
		expect(c.opciones?.vidaInicial).toBe(20);
		expect(c.equipos.map((e) => e.vidaCompartida)).toEqual([20, 20]);
	});

	it("Two-Headed Giant: 30 life and the engine sets up the teams", () => {
		const c = buildConfig(
			[seat(1), seat(2), seat(3), seat(4)],
			{ ...DEFAULT_LOCAL_SETTINGS, modo: "dosCabezas" },
			name,
		);
		expect(c.variantes.equipos).toEqual({ tipo: "dosCabezas" });
		expect(c.opciones?.vidaInicial).toBe(30);
		expect(c.equipos).toEqual([]);
	});

	it("each player gets a color in order", () => {
		const c = buildConfig([seat(1), seat(2), seat(3)], DEFAULT_LOCAL_SETTINGS, name);
		expect(new Set(c.jugadores.map((j) => j.color)).size).toBe(3);
	});
});

describe("teamsProblem", () => {
	it("without teams there is no problem", () => {
		expect(teamsProblem([seat(1), seat(2)], "ninguno")).toBeNull();
	});
	it("playing by teams needs one with two or more", () => {
		expect(teamsProblem([seat(1, 0), seat(2, 1)], "equipos")).toBe("sinCompaneros");
		expect(teamsProblem([seat(1), seat(2)], "equipos")).toBe("sinCompaneros");
		expect(teamsProblem([seat(1, 0), seat(2, 0), seat(3)], "equipos")).toBeNull();
	});
	it("Two-Headed Giant requires an even number from four", () => {
		const n = (k: number) => Array.from({ length: k }, (_, i) => seat(i));
		expect(teamsProblem(n(2), "dosCabezas")).toBe("dosCabezasPares");
		expect(teamsProblem(n(5), "dosCabezas")).toBe("dosCabezasPares");
		expect(teamsProblem(n(4), "dosCabezas")).toBeNull();
		expect(teamsProblem(n(10), "dosCabezas")).toBeNull();
	});
});

describe("Archenemy and Planechase", () => {
	const four = [seat(1), seat(2), seat(3), seat(4)];

	it("one archenemy against everyone: the others are a team without friendly fire", () => {
		const c = buildConfig(
			four,
			{ ...DEFAULT_LOCAL_SETTINGS, modo: "archienemigo", archienemigo: 2, fuegoAmigo: true },
			name,
			"Héroes",
		);
		expect(c.variantes.archenemy).toBe(2);
		// The friendly fire of the "by teams" mode does not count here.
		expect(c.variantes.equipos).toEqual({ tipo: "equipos", fuegoAmigo: false });
		expect(c.equipos).toHaveLength(1);
		expect(c.equipos[0].nombre).toBe("Héroes");
		expect(c.jugadores.map((j) => j.equipo)).toEqual([0, 0, undefined, 0]);
	});

	it("the archenemy's seat stays within the existing ones", () => {
		const c = buildConfig(
			[seat(1), seat(2)],
			{ ...DEFAULT_LOCAL_SETTINGS, modo: "archienemigo", archienemigo: 7 },
			name,
		);
		expect(c.variantes.archenemy).toBe(1);
	});

	it("outside the mode, there is no archenemy", () => {
		const c = buildConfig(four, { ...DEFAULT_LOCAL_SETTINGS, archienemigo: 3 }, name);
		expect(c.variantes.archenemy).toBeNull();
	});

	it("Planechase is turned on by itself and works with any mode", () => {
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

	it("Two-Headed Giant starts with 30 life", () => {
		const c = buildConfig(four, { ...DEFAULT_LOCAL_SETTINGS, modo: "dosCabezas" }, name);
		expect(c.opciones?.vidaInicial).toBe(30);
	});
});

describe("seat order", () => {
	it("moving a seat takes it to its place and leaves the others in order", () => {
		expect(orderAfterMove(4, 0, 2)).toEqual([1, 2, 0, 3]);
		expect(orderAfterMove(4, 3, 0)).toEqual([3, 0, 1, 2]);
		expect(orderAfterMove(4, 1, 1)).toEqual([0, 1, 2, 3]);
	});

	it("moving with out-of-range indices breaks nothing", () => {
		expect(orderAfterMove(3, 7, 0)).toEqual([0, 1, 2]);
		expect(orderAfterMove(3, 0, 99)).toEqual([1, 2, 0]);
		expect(orderAfterMove(3, 2, -4)).toEqual([2, 0, 1]);
	});

	it("random order is a permutation and depends on the randomness it is given", () => {
		for (const n of [1, 2, 5, 10]) {
			const o = randomOrder(n);
			expect([...o].sort((a, b) => a - b)).toEqual(Array.from({ length: n }, (_, i) => i));
		}
		expect(randomOrder(4, () => 0)).toEqual([1, 2, 3, 0]);
		expect(randomOrder(4, () => 0.999)).toEqual([0, 1, 2, 3]);
	});

	it("applies the order to a list", () => {
		expect(applyOrder(["a", "b", "c"], [2, 0, 1])).toEqual(["c", "a", "b"]);
	});

	const base: LocalSettings = { ...DEFAULT_LOCAL_SETTINGS, primero: 0, archienemigo: 2 };

	it("the first player and the archenemy are still the same players", () => {
		// The player at position 0 moves to 2, and the others go up one.
		const a = settingsAfterReorder(base, orderAfterMove(4, 0, 2));
		expect(a.primero).toBe(2);
		expect(a.archienemigo).toBe(1);
	});

	it("with no first player chosen it is still drawn at random", () => {
		expect(settingsAfterReorder({ ...base, primero: null }, [1, 0, 2, 3]).primero).toBeNull();
	});

	it("removing a seat relocates or clears whatever pointed to it", () => {
		expect(settingsAfterRemove(base, 1)).toMatchObject({ primero: 0, archienemigo: 1 });
		expect(settingsAfterRemove(base, 0)).toMatchObject({ primero: null, archienemigo: 1 });
		expect(settingsAfterRemove(base, 2)).toMatchObject({ primero: 0, archienemigo: 0 });
	});

	it("the first player goes in the configuration, and only if it exists", () => {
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

describe("teammates' hands", () => {
	it("visible by default; turned off, the team hand is private", () => {
		expect(variantsFrom(DEFAULT_LOCAL_SETTINGS).manoPrivadaEnEquipo).toBe(false);
		expect(
			variantsFrom({ ...DEFAULT_LOCAL_SETTINGS, manoDelCompanero: false }).manoPrivadaEnEquipo,
		).toBe(true);
	});
});

describe("moving a seat up and down with the buttons", () => {
	it("moves one place and does not go past the edges", async () => {
		const { orderAfterShift } = await import("../local-config");
		expect(orderAfterShift(4, 2, -1)).toEqual([0, 2, 1, 3]);
		expect(orderAfterShift(4, 1, 1)).toEqual([0, 2, 1, 3]);
		expect(orderAfterShift(4, 0, -1)).toBeNull();
		expect(orderAfterShift(4, 3, 1)).toBeNull();
		expect(orderAfterShift(4, 9, -1)).toBeNull();
	});

	it("in a room, the host stays first", async () => {
		const { orderAfterShift } = await import("../local-config");
		// Moving up to seat 1 would put it before the host (seat 0).
		expect(orderAfterShift(4, 1, -1, 1)).toBeNull();
		expect(orderAfterShift(4, 2, -1, 1)).toEqual([0, 2, 1, 3]);
		// And the host does not move.
		expect(orderAfterShift(4, 0, 1, 1)).toBeNull();
	});

	it("the buttons call reorder with the new order, or are disabled", async () => {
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
