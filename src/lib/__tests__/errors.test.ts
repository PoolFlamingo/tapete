import { describe, expect, it } from "vitest";
import { errorMessage, isAppError } from "@/lib/errors";

const t = (es: string, vars?: Record<string, string | number>) =>
	vars ? `${es}|${JSON.stringify(vars)}` : es;

describe("mensajeDeError", () => {
	it("traduce un AppError por su código", () => {
		const e = { code: "Cancelled", params: {} };
		expect(isAppError(e)).toBe(true);
		expect(errorMessage(e, t)).toBe("Cancelled.|{}");
	});

	it("no confunde un objeto cualquiera con un AppError", () => {
		expect(isAppError({ code: "NoExiste" })).toBe(false);
		expect(isAppError(null)).toBe(false);
	});

	it("deja pasar un Error normal y cualquier otra cosa", () => {
		expect(errorMessage(new Error("boom"), t)).toBe("boom");
		expect(errorMessage("texto", t)).toBe("texto");
	});

	it("un rechazo de la mesa sale con el texto de su motivo", () => {
		const e = { code: "Rejected", params: { motivo: "SinPermiso" } };
		expect(errorMessage(e, t)).toBe(
			'That belongs to another player: you can\'t touch it.|{"motivo":"SinPermiso"}',
		);
		// Un motivo desconocido, con el texto general.
		const other = { code: "Rejected", params: { motivo: "Nuevo" } };
		expect(errorMessage(other, t)).toBe(
			'The table doesn\'t allow that right now.|{"motivo":"Nuevo"}',
		);
	});

	it("actualizar con la mesa abierta dice que se acabe la partida", () => {
		const e = { code: "Busy", params: { motivo: "partida" } };
		expect(errorMessage(e, t)).toBe(
			'A game is open: finish it or leave the table to update.|{"motivo":"partida"}',
		);
		expect(errorMessage({ code: "Busy", params: {} }, t)).toBe(
			"A job is running; wait for it to finish.|{}",
		);
	});
});
