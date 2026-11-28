import { describe, expect, it } from "vitest";
import type { Variants } from "@/bindings/Variants";
import { areTeammates, attacksTeammate, hasFriendlyFire } from "../teams";

const players = { 0: { team: 0 }, 1: { team: 0 }, 2: { team: 1 }, 3: { team: null } };
const v = (teams: Variants["teams"]): Variants => ({
	teams: teams,
	archenemy: null,
	planechase: false,
	privateHandsInTeam: false,
});

describe("teams on screen", () => {
	it("they are teammates with the same team and never without a team or with oneself", () => {
		expect(areTeammates(players, 0, 1)).toBe(true);
		expect(areTeammates(players, 0, 2)).toBe(false);
		expect(areTeammates(players, 3, 3)).toBe(false);
		expect(areTeammates(players, 0, 0)).toBe(false);
		expect(areTeammates(players, 0, 9)).toBe(false);
	});

	it("there is friendly fire without teams and with the option on", () => {
		expect(hasFriendlyFire(null)).toBe(true);
		expect(hasFriendlyFire(v({ type: "none" }))).toBe(true);
		expect(hasFriendlyFire(v({ type: "teams", friendlyFire: true }))).toBe(true);
		expect(hasFriendlyFire(v({ type: "teams", friendlyFire: false }))).toBe(false);
		expect(hasFriendlyFire(v({ type: "twoHeadedGiant" }))).toBe(false);
	});

	it("only warns of an attack on a teammate without friendly fire", () => {
		const without = v({ type: "teams", friendlyFire: false });
		expect(attacksTeammate(players, without, 0, 1)).toBe(true);
		expect(attacksTeammate(players, without, 0, 2)).toBe(false);
		expect(attacksTeammate(players, v({ type: "teams", friendlyFire: true }), 0, 1)).toBe(false);
		expect(attacksTeammate(players, v({ type: "twoHeadedGiant" }), 0, 1)).toBe(true);
	});
});
