import { describe, expect, it } from "vitest";
import { formatDuration, type PlayerStatus, standingWinners } from "../game-end-logic";

const states =
	(m: Record<number, PlayerStatus>) =>
	(id: number): PlayerStatus | undefined =>
		m[id];
const alive = (team: number | null = null): PlayerStatus => ({ eliminado: false, equipo: team });
const out = (team: number | null = null): PlayerStatus => ({ eliminado: true, equipo: team });

describe("standingWinners", () => {
	it("the only one still standing", () => {
		const e = states({ 0: out(), 1: alive(), 2: out() });
		expect(standingWinners([0, 1, 2], e)).toEqual([1]);
	});
	it("with two or more standing, nobody", () => {
		const e = states({ 0: alive(), 1: alive(), 2: out() });
		expect(standingWinners([0, 1, 2], e)).toEqual([]);
	});
	it("with teams, the whole remaining team", () => {
		const e = states({ 0: alive(0), 1: alive(0), 2: out(1), 3: out(1) });
		expect(standingWinners([0, 1, 2, 3], e)).toEqual([0, 1]);
	});
	it("with different teams standing, nobody", () => {
		const e = states({ 0: alive(0), 1: out(0), 2: alive(1), 3: out(1) });
		expect(standingWinners([0, 1, 2, 3], e)).toEqual([]);
	});
	it("in solitaire or with nobody, nobody", () => {
		expect(standingWinners([0], states({ 0: alive() }))).toEqual([]);
		expect(standingWinners([0, 1], states({ 0: out(), 1: out() }))).toEqual([]);
	});
});

describe("formatDuration", () => {
	it("minutes and seconds, and hours if needed", () => {
		expect(formatDuration(0)).toBe("0:00");
		expect(formatDuration(65_000)).toBe("1:05");
		expect(formatDuration(3_723_000)).toBe("1:02:03");
		expect(formatDuration(-5)).toBe("0:00");
	});
});
