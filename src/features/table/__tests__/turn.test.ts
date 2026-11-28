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

describe("quién juega", () => {
	it("en una partida empezada, quien tiene el turno", () => {
		expect(whoPlays(table(), null)).toEqual({
			id: 1,
			nombre: "Bea",
			color: "#00f",
			empezando: false,
			mio: false,
		});
	});

	it("durante el mulligan, quien va a empezar", () => {
		const q = whoPlays(table({ numero: 0, mulligan: true, activo: 1, primero: 0 }), null);
		expect(q?.id).toBe(0);
		expect(q?.empezando).toBe(true);
	});

	it("«mío» solo en red: en local el «yo» es a quien se mira", () => {
		const m = table({ activo: 0, yo: 0 });
		expect(whoPlays(m, null)?.mio).toBe(false);
		expect(whoPlays(m, "anfitrion")?.mio).toBe(true);
		expect(whoPlays(m, "jugador")?.mio).toBe(true);
		expect(whoPlays(m, "espectador")?.mio).toBe(false);
	});

	it("no señala nada en solitario ni con la partida terminada", () => {
		expect(whoPlays(table({ n: 1 }), null)).toBeNull();
		expect(whoPlays(table({ fin: true }), null)).toBeNull();
	});

	it("con equipos, el color del equipo", () => {
		const m = table();
		(m.jugadores[1] as { equipo?: number }).equipo = 7;
		(m.general as unknown as { equipos: unknown[] }).equipos = [{ id: 7, color: "#0f0" }];
		expect(whoPlays(m, null)?.color).toBe("#0f0");
	});
});
