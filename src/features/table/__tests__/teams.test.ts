import { describe, expect, it } from "vitest";
import type { Variants } from "@/bindings/Variants";
import { areTeammates, attacksTeammate, hasFriendlyFire } from "../teams";

const players = { 0: { equipo: 0 }, 1: { equipo: 0 }, 2: { equipo: 1 }, 3: { equipo: null } };
const v = (teams: Variants["equipos"]): Variants => ({
	equipos: teams,
	archenemy: null,
	planechase: false,
	manoPrivadaEnEquipo: false,
});

describe("equipos en pantalla", () => {
	it("son compañeros con el mismo equipo y nunca sin equipo ni consigo mismo", () => {
		expect(areTeammates(players, 0, 1)).toBe(true);
		expect(areTeammates(players, 0, 2)).toBe(false);
		expect(areTeammates(players, 3, 3)).toBe(false);
		expect(areTeammates(players, 0, 0)).toBe(false);
		expect(areTeammates(players, 0, 9)).toBe(false);
	});

	it("hay fuego amigo sin equipos y con la opción encendida", () => {
		expect(hasFriendlyFire(null)).toBe(true);
		expect(hasFriendlyFire(v({ tipo: "ninguno" }))).toBe(true);
		expect(hasFriendlyFire(v({ tipo: "equipos", fuegoAmigo: true }))).toBe(true);
		expect(hasFriendlyFire(v({ tipo: "equipos", fuegoAmigo: false }))).toBe(false);
		expect(hasFriendlyFire(v({ tipo: "dosCabezas" }))).toBe(false);
	});

	it("avisa solo de un ataque a un compañero sin fuego amigo", () => {
		const without = v({ tipo: "equipos", fuegoAmigo: false });
		expect(attacksTeammate(players, without, 0, 1)).toBe(true);
		expect(attacksTeammate(players, without, 0, 2)).toBe(false);
		expect(attacksTeammate(players, v({ tipo: "equipos", fuegoAmigo: true }), 0, 1)).toBe(false);
		expect(attacksTeammate(players, v({ tipo: "dosCabezas" }), 0, 1)).toBe(true);
	});
});
