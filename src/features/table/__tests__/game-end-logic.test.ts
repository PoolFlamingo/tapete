import { describe, expect, it } from "vitest";
import { formatDuration, type PlayerStatus, standingWinners } from "../game-end-logic";

const states =
	(m: Record<number, PlayerStatus>) =>
	(id: number): PlayerStatus | undefined =>
		m[id];
const alive = (team: number | null = null): PlayerStatus => ({ eliminado: false, equipo: team });
const out = (team: number | null = null): PlayerStatus => ({ eliminado: true, equipo: team });

describe("ganadoresEnPie", () => {
	it("el único que sigue en pie", () => {
		const e = states({ 0: out(), 1: alive(), 2: out() });
		expect(standingWinners([0, 1, 2], e)).toEqual([1]);
	});
	it("con dos o más en pie, nadie", () => {
		const e = states({ 0: alive(), 1: alive(), 2: out() });
		expect(standingWinners([0, 1, 2], e)).toEqual([]);
	});
	it("con equipos, todo el equipo que queda", () => {
		const e = states({ 0: alive(0), 1: alive(0), 2: out(1), 3: out(1) });
		expect(standingWinners([0, 1, 2, 3], e)).toEqual([0, 1]);
	});
	it("con equipos distintos en pie, nadie", () => {
		const e = states({ 0: alive(0), 1: out(0), 2: alive(1), 3: out(1) });
		expect(standingWinners([0, 1, 2, 3], e)).toEqual([]);
	});
	it("en solitario o sin nadie, nadie", () => {
		expect(standingWinners([0], states({ 0: alive() }))).toEqual([]);
		expect(standingWinners([0, 1], states({ 0: out(), 1: out() }))).toEqual([]);
	});
});

describe("formatoDuracion", () => {
	it("minutos y segundos, y horas si hacen falta", () => {
		expect(formatDuration(0)).toBe("0:00");
		expect(formatDuration(65_000)).toBe("1:05");
		expect(formatDuration(3_723_000)).toBe("1:02:03");
		expect(formatDuration(-5)).toBe("0:00");
	});
});
