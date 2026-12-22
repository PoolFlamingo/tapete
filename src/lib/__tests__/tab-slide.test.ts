import { describe, expect, it } from "vitest";
import { boxBetween, clipOf, cornersOnTheWay, inLine, movesOf } from "../tab-slide";

const box = (left: number, width: number) => ({ left, top: 0, width, height: 30 });
const SQUARE = ["0px", "0px", "0px", "0px"] as const;

describe("the highlight that slides between tabs", () => {
	it("starts exactly over the previous tab and ends exactly over its own", () => {
		const group = { width: 200, height: 30 };
		expect(clipOf(group, box(0, 60), ["8px", "0px", "0px", "8px"])).toBe(
			"inset(0px 140px 0px 0px round 8px 0px 0px 8px)",
		);
		expect(clipOf(group, box(60, 100), SQUARE)).toBe(
			"inset(0px 40px 0px 60px round 0px 0px 0px 0px)",
		);
	});
	it("is round all round on its way, and square only between square tabs", () => {
		expect(cornersOnTheWay(["8px", "0px", "0px", "8px"], SQUARE)).toEqual([
			"8px",
			"8px",
			"8px",
			"8px",
		]);
		expect(cornersOnTheWay(SQUARE, SQUARE)).toEqual([...SQUARE]);
	});
	it("goes along a row or a column, and never diagonally in a group that wraps", () => {
		expect(inLine(box(0, 60), box(100, 90))).toBe(true);
		expect(inLine(box(0, 60), { ...box(0, 60), top: 30 })).toBe(true);
		expect(inLine(box(0, 60), { ...box(0, 110), top: 30 })).toBe(false);
	});
	it("a new choice in mid-way starts from where the highlight is", () => {
		expect(boxBetween(box(0, 60), box(100, 100), 0.5)).toEqual(box(50, 80));
	});
});

describe("which tabs change", () => {
	const groupOf = (e: string) => (e.startsWith("a") ? "A" : e.startsWith("b") ? "B" : null);
	const off = (target: string) => ({ target, before: "true", now: "false" });
	const on = (target: string) => ({ target, before: "false", now: "true" });
	it("pairs the one that is left with the one that is chosen, group by group", () => {
		expect(movesOf([off("a1"), on("b2"), on("a3"), off("b1")], groupOf)).toEqual([
			{ group: "A", from: "a1", to: "a3" },
			{ group: "B", from: "b1", to: "b2" },
		]);
	});
	it("nothing on the first choice, on emptying it or outside a group (a switch)", () => {
		expect(movesOf([on("a1")], groupOf)).toEqual([]);
		expect(movesOf([off("a1")], groupOf)).toEqual([]);
		expect(movesOf([off("x"), on("y")], groupOf)).toEqual([]);
		expect(movesOf([{ target: "a1", before: "true", now: "true" }], groupOf)).toEqual([]);
	});
});
