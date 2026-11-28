import { describe, expect, it } from "vitest";
import { errorMessage, isAppError } from "@/lib/errors";

const t = (es: string, vars?: Record<string, string | number>) =>
	vars ? `${es}|${JSON.stringify(vars)}` : es;

describe("errorMessage", () => {
	it("translates an AppError by its code", () => {
		const e = { code: "Cancelled", params: {} };
		expect(isAppError(e)).toBe(true);
		expect(errorMessage(e, t)).toBe("Cancelled.|{}");
	});

	it("does not mistake any object for an AppError", () => {
		expect(isAppError({ code: "NoExiste" })).toBe(false);
		expect(isAppError(null)).toBe(false);
	});

	it("lets a normal Error and anything else through", () => {
		expect(errorMessage(new Error("boom"), t)).toBe("boom");
		expect(errorMessage("texto", t)).toBe("texto");
	});

	it("a table rejection comes out with the text of its reason", () => {
		const e = { code: "Rejected", params: { motivo: "NotPermitted" } };
		expect(errorMessage(e, t)).toBe(
			'That belongs to another player: you can\'t touch it.|{"motivo":"NotPermitted"}',
		);
		// An unknown reason, with the general text.
		const other = { code: "Rejected", params: { motivo: "Nuevo" } };
		expect(errorMessage(other, t)).toBe(
			'The table doesn\'t allow that right now.|{"motivo":"Nuevo"}',
		);
	});

	it("updating with the table open says to finish the game", () => {
		const e = { code: "Busy", params: { motivo: "partida" } };
		expect(errorMessage(e, t)).toBe(
			'A game is open: finish it or leave the table to update.|{"motivo":"partida"}',
		);
		expect(errorMessage({ code: "Busy", params: {} }, t)).toBe(
			"A job is running; wait for it to finish.|{}",
		);
	});
});
