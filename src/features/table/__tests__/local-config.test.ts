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
	name: ` J${i} `,
	deckId: `d${i}`,
	team: team,
});
const name = (n: number) => `Equipo ${n}`;

describe("buildConfig", () => {
	it("unidentified cards are only asked for when chosen", () => {
		const seats = [seat(1), seat(2)];
		expect(buildConfig(seats, DEFAULT_LOCAL_SETTINGS, name).unidentified).toBeUndefined();
		const on = { ...DEFAULT_LOCAL_SETTINGS, unidentified: true };
		expect(buildConfig(seats, on, name).unidentified).toBe(true);
	});
	it("the shared commander tax is off by default and only goes in Commander", () => {
		const seats = [seat(1), seat(2)];
		const shared = (a: Partial<LocalSettings>) =>
			buildConfig(seats, { ...DEFAULT_LOCAL_SETTINGS, ...a }, name).variants.sharedTax;
		expect(shared({})).toBe(false);
		expect(shared({ sharedTax: true })).toBe(true);
		expect(shared({ sharedTax: true, format: "constructed" })).toBe(false);
	});
	it("life and mulligan are those of the format until they are changed", () => {
		const options = (a: Partial<LocalSettings>) =>
			buildConfig([seat(1), seat(2)], { ...DEFAULT_LOCAL_SETTINGS, ...a }, name).options;
		expect(options({})).toMatchObject({ startingLife: 40, mulligan: "londonFirstFree" });
		expect(options({ format: "constructed" })).toMatchObject({
			startingLife: 20,
			mulligan: "london",
		});
		expect(options({ mode: "twoHeaded" })?.startingLife).toBe(30);
		expect(options({ startingLife: 25, mulligan: "free" })).toMatchObject({
			startingLife: 25,
			mulligan: "free",
		});
	});
	it("a team that shares its life starts with the one chosen", () => {
		const s = { ...DEFAULT_LOCAL_SETTINGS, mode: "teams" as const, sharedLife: true };
		const c = buildConfig([seat(1, 0), seat(2, 0)], { ...s, startingLife: 60 }, name);
		expect(c.teams[0]?.sharedLife).toBe(60);
	});
	it("without teams sends none", () => {
		const c = buildConfig([seat(1), seat(2, 0)], DEFAULT_LOCAL_SETTINGS, name);
		expect(c.variants.teams).toEqual({ type: "none" });
		expect(c.teams).toEqual([]);
		// Even if the seat had a team noted down, without the mode it does not count.
		expect(c.players.every((j) => j.team === undefined)).toBe(true);
		expect(c.players[0].name).toBe("J1");
		expect(c.options?.startingLife).toBe(40);
	});

	it("draws at the start of the turn unless it was turned off", () => {
		const seats = [seat(1), seat(2)];
		expect(buildConfig(seats, DEFAULT_LOCAL_SETTINGS, name).options?.assists.drawAtStart).toBe(
			true,
		);
		const off = buildConfig(seats, { ...DEFAULT_LOCAL_SETTINGS, drawAtStart: false }, name);
		expect(off.options?.assists.drawAtStart).toBe(false);
		// The other assists keep their factory value.
		expect(off.options?.assists.untapAtStart).toBe(true);
	});

	it("by teams: creates only those with people and distributes them", () => {
		const seats = [seat(1, 0), seat(2, 0), seat(3, 2), seat(4, 2), seat(5)];
		const c = buildConfig(
			seats,
			{ ...DEFAULT_LOCAL_SETTINGS, mode: "teams", friendlyFire: true },
			name,
		);
		expect(c.variants.teams).toEqual({ type: "teams", friendlyFire: true });
		expect(c.teams.map((e) => [e.id, e.name])).toEqual([
			[0, "Equipo 1"],
			[2, "Equipo 3"],
		]);
		expect(c.teams.every((e) => e.sharedLife === null)).toBe(true);
		expect(c.players.map((j) => j.team)).toEqual([0, 0, 2, 2, undefined]);
	});

	it("with shared life, each team gets the starting life", () => {
		const c = buildConfig(
			[seat(1, 0), seat(2, 0), seat(3, 1), seat(4, 1)],
			{ ...DEFAULT_LOCAL_SETTINGS, format: "free", mode: "teams", sharedLife: true },
			name,
		);
		expect(c.options?.startingLife).toBe(20);
		expect(c.teams.map((e) => e.sharedLife)).toEqual([20, 20]);
	});

	it("Two-Headed Giant: 30 life and the engine sets up the teams", () => {
		const c = buildConfig(
			[seat(1), seat(2), seat(3), seat(4)],
			{ ...DEFAULT_LOCAL_SETTINGS, mode: "twoHeaded" },
			name,
		);
		expect(c.variants.teams).toEqual({ type: "twoHeadedGiant" });
		expect(c.options?.startingLife).toBe(30);
		expect(c.teams).toEqual([]);
	});

	it("each player gets a color in order", () => {
		const c = buildConfig([seat(1), seat(2), seat(3)], DEFAULT_LOCAL_SETTINGS, name);
		expect(new Set(c.players.map((j) => j.color)).size).toBe(3);
	});
});

describe("teamsProblem", () => {
	it("without teams there is no problem", () => {
		expect(teamsProblem([seat(1), seat(2)], "none")).toBeNull();
	});
	it("playing by teams needs one with two or more", () => {
		expect(teamsProblem([seat(1, 0), seat(2, 1)], "teams")).toBe("noTeammates");
		expect(teamsProblem([seat(1), seat(2)], "teams")).toBe("noTeammates");
		expect(teamsProblem([seat(1, 0), seat(2, 0), seat(3)], "teams")).toBeNull();
	});
	it("Two-Headed Giant requires an even number from four", () => {
		const n = (k: number) => Array.from({ length: k }, (_, i) => seat(i));
		expect(teamsProblem(n(2), "twoHeaded")).toBe("twoHeadedPairs");
		expect(teamsProblem(n(5), "twoHeaded")).toBe("twoHeadedPairs");
		expect(teamsProblem(n(4), "twoHeaded")).toBeNull();
		expect(teamsProblem(n(10), "twoHeaded")).toBeNull();
	});
});

describe("Archenemy and Planechase", () => {
	const four = [seat(1), seat(2), seat(3), seat(4)];

	it("one archenemy against everyone: the others are a team without friendly fire", () => {
		const c = buildConfig(
			four,
			{ ...DEFAULT_LOCAL_SETTINGS, mode: "archenemy", archenemy: 2, friendlyFire: true },
			name,
			"Héroes",
		);
		expect(c.variants.archenemy).toBe(2);
		// The friendly fire of the "by teams" mode does not count here.
		expect(c.variants.teams).toEqual({ type: "teams", friendlyFire: false });
		expect(c.teams).toHaveLength(1);
		expect(c.teams[0].name).toBe("Héroes");
		expect(c.players.map((j) => j.team)).toEqual([0, 0, undefined, 0]);
	});

	it("the archenemy's seat stays within the existing ones", () => {
		const c = buildConfig(
			[seat(1), seat(2)],
			{ ...DEFAULT_LOCAL_SETTINGS, mode: "archenemy", archenemy: 7 },
			name,
		);
		expect(c.variants.archenemy).toBe(1);
	});

	it("outside the mode, there is no archenemy", () => {
		const c = buildConfig(four, { ...DEFAULT_LOCAL_SETTINGS, archenemy: 3 }, name);
		expect(c.variants.archenemy).toBeNull();
	});

	it("Planechase is turned on by itself and works with any mode", () => {
		expect(buildConfig(four, DEFAULT_LOCAL_SETTINGS, name).variants.planechase).toBe(false);
		for (const mode of ["none", "teams", "twoHeaded", "archenemy"] as const) {
			const c = buildConfig(
				four,
				{ ...DEFAULT_LOCAL_SETTINGS, mode: mode, planechase: true },
				name,
			);
			expect(c.variants.planechase).toBe(true);
		}
	});

	it("Two-Headed Giant starts with 30 life", () => {
		const c = buildConfig(four, { ...DEFAULT_LOCAL_SETTINGS, mode: "twoHeaded" }, name);
		expect(c.options?.startingLife).toBe(30);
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

	const base: LocalSettings = { ...DEFAULT_LOCAL_SETTINGS, first: 0, archenemy: 2 };

	it("the first player and the archenemy are still the same players", () => {
		// The player at position 0 moves to 2, and the others go up one.
		const a = settingsAfterReorder(base, orderAfterMove(4, 0, 2));
		expect(a.first).toBe(2);
		expect(a.archenemy).toBe(1);
	});

	it("with no first player chosen it is still drawn at random", () => {
		expect(settingsAfterReorder({ ...base, first: null }, [1, 0, 2, 3]).first).toBeNull();
	});

	it("removing a seat relocates or clears whatever pointed to it", () => {
		expect(settingsAfterRemove(base, 1)).toMatchObject({ first: 0, archenemy: 1 });
		expect(settingsAfterRemove(base, 0)).toMatchObject({ first: null, archenemy: 1 });
		expect(settingsAfterRemove(base, 2)).toMatchObject({ first: 0, archenemy: 0 });
	});

	it("the first player goes in the configuration, and only if it exists", () => {
		const two = [seat(1), seat(2)];
		expect(buildConfig(two, { ...DEFAULT_LOCAL_SETTINGS, first: 1 }, name).first).toBe(1);
		expect(
			buildConfig(two, { ...DEFAULT_LOCAL_SETTINGS, first: null }, name).first,
		).toBeUndefined();
		expect(buildConfig(two, { ...DEFAULT_LOCAL_SETTINGS, first: 5 }, name).first).toBeUndefined();
	});
});

describe("changing deck between games", () => {
	it("off by default; on, it goes in the configuration", () => {
		const two = [seat(1), seat(2)];
		expect(buildConfig(two, DEFAULT_LOCAL_SETTINGS, name).deckChange).toBeUndefined();
		expect(buildConfig(two, { ...DEFAULT_LOCAL_SETTINGS, deckChange: true }, name).deckChange).toBe(
			true,
		);
	});
});

describe("teammates' hands", () => {
	it("visible by default; turned off, the team hand is private", () => {
		expect(variantsFrom(DEFAULT_LOCAL_SETTINGS).privateHandsInTeam).toBe(false);
		expect(
			variantsFrom({ ...DEFAULT_LOCAL_SETTINGS, teammateHand: false }).privateHandsInTeam,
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
		b.upload?.();
		b.download?.();
		expect(order).toEqual([
			[1, 0, 2],
			[0, 2, 1],
		]);
		const first = seatButtons(3, 0, () => {});
		expect(first.upload).toBeNull();
		expect(first.download).not.toBeNull();
	});
});
