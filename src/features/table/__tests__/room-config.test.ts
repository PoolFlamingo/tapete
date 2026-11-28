import { describe, expect, it } from "vitest";
import type { RoomMember } from "@/bindings/RoomMember";
import { sameOrder, seatedIds, syncSeats } from "../room-config";

const row = (id: number, role: "jugador" | "espectador", deck: string | null): RoomMember => ({
	id,
	apodo: `J${id}`,
	rol: role,
	deck,
});

describe("seatedIds", () => {
	it("are the host and the players with a deck, not spectators or those without a deck", () => {
		const room = [
			row(0, "jugador", null),
			row(3, "jugador", "Mazo"),
			row(4, "espectador", null),
			row(5, "jugador", null),
			row(6, "jugador", "Otro"),
		];
		// The host sits down even without having chosen a deck name yet.
		expect(seatedIds(room)).toEqual([0, 3, 6]);
	});
});

describe("syncSeats", () => {
	it("without changes keeps the same order", () => {
		expect(syncSeats([0, 3, 2, 1], [0, 1, 2, 3])).toEqual({
			ids: [0, 3, 2, 1],
			quitados: [],
		});
	});

	it("newcomers sit at the end", () => {
		expect(syncSeats([0, 2, 1], [0, 1, 2, 4])).toEqual({
			ids: [0, 2, 1, 4],
			quitados: [],
		});
	});

	it("those who leave are removed and where they were is reported, highest to lowest", () => {
		expect(syncSeats([0, 3, 2, 1], [0, 1, 3])).toEqual({
			ids: [0, 3, 1],
			quitados: [2],
		});
		expect(syncSeats([0, 3, 2, 1], [0, 2])).toEqual({
			ids: [0, 2],
			quitados: [3, 1],
		});
	});

	it("the host always goes first", () => {
		expect(syncSeats([], [0, 1, 2]).ids).toEqual([0, 1, 2]);
		expect(syncSeats([2, 0, 1], [0, 1, 2]).ids).toEqual([0, 2, 1]);
	});
});

describe("sameOrder", () => {
	it("compares lists", () => {
		expect(sameOrder([0, 1], [0, 1])).toBe(true);
		expect(sameOrder([0, 1], [1, 0])).toBe(false);
		expect(sameOrder([0], [0, 1])).toBe(false);
	});
});
