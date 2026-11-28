import { describe, expect, it } from "vitest";
import type { Table } from "@/stores/table-store";
import { whoPlays } from "../turn";

const table = (
	changes: {
		number?: number;
		isActive?: number;
		first?: number;
		mulligan?: boolean;
		end?: boolean;
		me?: number | null;
		n?: number;
	} = {},
) => {
	const {
		number: turnNumber = 3,
		isActive: active = 1,
		first = 0,
		mulligan = false,
		end: ended = false,
		me = 0,
	} = changes;
	const n = changes.n ?? 2;
	return {
		seats: Array.from({ length: n }, (_, i) => i),
		players: { 0: { name: "Ana", color: "#f00" }, 1: { name: "Bea", color: "#00f" } },
		me: me,
		general: {
			turn: { number: turnNumber, active: active, first: first },
			mulligan: mulligan ? { decided: [] } : null,
			end: ended ? {} : null,
			teams: [],
		},
	} as unknown as Pick<Table, "general" | "players" | "seats" | "me">;
};

describe("who plays", () => {
	it("in a started game, whoever has the turn", () => {
		expect(whoPlays(table(), null)).toEqual({
			id: 1,
			name: "Bea",
			color: "#00f",
			starting: false,
			mine: false,
		});
	});

	it("during the mulligan, whoever is going to start", () => {
		const q = whoPlays(table({ number: 0, mulligan: true, isActive: 1, first: 0 }), null);
		expect(q?.id).toBe(0);
		expect(q?.starting).toBe(true);
	});

	it("«mine» only over the network: in a local game «me» is whoever is being viewed", () => {
		const m = table({ isActive: 0, me: 0 });
		expect(whoPlays(m, null)?.mine).toBe(false);
		expect(whoPlays(m, "host")?.mine).toBe(true);
		expect(whoPlays(m, "player")?.mine).toBe(true);
		expect(whoPlays(m, "spectator")?.mine).toBe(false);
	});

	it("points at nothing in solitaire or once the game is over", () => {
		expect(whoPlays(table({ n: 1 }), null)).toBeNull();
		expect(whoPlays(table({ end: true }), null)).toBeNull();
	});

	it("with teams, the team color", () => {
		const m = table();
		(m.players[1] as { team?: number }).team = 7;
		(m.general as unknown as { teams: unknown[] }).teams = [{ id: 7, color: "#0f0" }];
		expect(whoPlays(m, null)?.color).toBe("#0f0");
	});
});
