import { describe, expect, it } from "vitest";
import type { Table } from "@/stores/table-store";
import { whoPlays } from "../turn";

const table = (
	changes: {
		numero?: number;
		activo?: number;
		primero?: number;
		mulligan?: boolean;
		fin?: boolean;
		yo?: number | null;
		n?: number;
	} = {},
) => {
	const {
		numero: turnNumber = 3,
		activo: active = 1,
		primero: first = 0,
		mulligan = false,
		fin: end = false,
		yo: me = 0,
	} = changes;
	const n = changes.n ?? 2;
	return {
		asientos: Array.from({ length: n }, (_, i) => i),
		jugadores: { 0: { nombre: "Ana", color: "#f00" }, 1: { nombre: "Bea", color: "#00f" } },
		yo: me,
		general: {
			turno: { numero: turnNumber, activo: active, primero: first },
			mulligan: mulligan ? { decididos: [] } : null,
			fin: end ? {} : null,
			equipos: [],
		},
	} as unknown as Pick<Table, "general" | "jugadores" | "asientos" | "yo">;
};

describe("who plays", () => {
	it("in a started game, whoever has the turn", () => {
		expect(whoPlays(table(), null)).toEqual({
			id: 1,
			nombre: "Bea",
			color: "#00f",
			empezando: false,
			mio: false,
		});
	});

	it("during the mulligan, whoever is going to start", () => {
		const q = whoPlays(table({ numero: 0, mulligan: true, activo: 1, primero: 0 }), null);
		expect(q?.id).toBe(0);
		expect(q?.empezando).toBe(true);
	});

	it("«mine» only over the network: in a local game «me» is whoever is being viewed", () => {
		const m = table({ activo: 0, yo: 0 });
		expect(whoPlays(m, null)?.mio).toBe(false);
		expect(whoPlays(m, "anfitrion")?.mio).toBe(true);
		expect(whoPlays(m, "jugador")?.mio).toBe(true);
		expect(whoPlays(m, "espectador")?.mio).toBe(false);
	});

	it("points at nothing in solitaire or once the game is over", () => {
		expect(whoPlays(table({ n: 1 }), null)).toBeNull();
		expect(whoPlays(table({ fin: true }), null)).toBeNull();
	});

	it("with teams, the team color", () => {
		const m = table();
		(m.jugadores[1] as { equipo?: number }).equipo = 7;
		(m.general as unknown as { equipos: unknown[] }).equipos = [{ id: 7, color: "#0f0" }];
		expect(whoPlays(m, null)?.color).toBe("#0f0");
	});
});
