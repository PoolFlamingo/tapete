import { describe, expect, it } from "vitest";
import type { RoomMember } from "@/bindings/RoomMember";
import { sameOrder, seatedIds, syncSeats } from "../room-config";

const row = (id: number, role: "jugador" | "espectador", deck: string | null): RoomMember => ({
	id,
	apodo: `J${id}`,
	rol: role,
	deck,
});

describe("sentados", () => {
	it("son el anfitrión y los jugadores con deck, no los que miran ni los sin deck", () => {
		const room = [
			row(0, "jugador", null),
			row(3, "jugador", "Mazo"),
			row(4, "espectador", null),
			row(5, "jugador", null),
			row(6, "jugador", "Otro"),
		];
		// El anfitrión se sienta aunque aún no haya elegido nombre de deck.
		expect(seatedIds(room)).toEqual([0, 3, 6]);
	});
});

describe("sincronizarAsientos", () => {
	it("sin cambios deja el mismo orden", () => {
		expect(syncSeats([0, 3, 2, 1], [0, 1, 2, 3])).toEqual({
			ids: [0, 3, 2, 1],
			quitados: [],
		});
	});

	it("los que llegan se sientan al final", () => {
		expect(syncSeats([0, 2, 1], [0, 1, 2, 4])).toEqual({
			ids: [0, 2, 1, 4],
			quitados: [],
		});
	});

	it("los que se van se quitan y se dice dónde estaban, de mayor a menor", () => {
		expect(syncSeats([0, 3, 2, 1], [0, 1, 3])).toEqual({
			ids: [0, 3, 1],
			quitados: [2],
		});
		expect(syncSeats([0, 3, 2, 1], [0, 2])).toEqual({
			ids: [0, 2],
			quitados: [3, 1],
		});
	});

	it("el anfitrión siempre va el primero", () => {
		expect(syncSeats([], [0, 1, 2]).ids).toEqual([0, 1, 2]);
		expect(syncSeats([2, 0, 1], [0, 1, 2]).ids).toEqual([0, 2, 1]);
	});
});

describe("mismoOrden", () => {
	it("compara listas", () => {
		expect(sameOrder([0, 1], [0, 1])).toBe(true);
		expect(sameOrder([0, 1], [1, 0])).toBe(false);
		expect(sameOrder([0], [0, 1])).toBe(false);
	});
});
