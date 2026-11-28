import { describe, expect, it } from "vitest";
import { columnsThatFit, gridClasses, type ListColumn, listTemplate } from "../layout";

const COLS: ListColumn[] = [
	{ id: "name", px: 240 },
	{ id: "colors", px: 96 },
	{ id: "kind", px: 104, remove: 5 },
	{ id: "cards", px: 64, mobile: true },
	{ id: "cost", px: 96, remove: 4 },
	{ id: "price", px: 80, remove: 6 },
	{ id: "language", px: 120, remove: 2 },
	{ id: "custom", px: 64, remove: 1 },
	{ id: "modified", px: 112 },
	{ id: "opened", px: 112, remove: 3 },
];

const desktop = { checkboxes: true, mobile: false, touch: false };
const ids = (c: ListColumn[]) => c.map((x) => x.id);

describe("gridClasses", () => {
	it("mobile gets two columns, and one below 360 px, whatever the size", () => {
		for (const t of ["s", "m", "l"] as const) {
			const c = gridClasses("phone", t);
			expect(c).toContain("grid-cols-1");
			expect(c).toContain("min-[360px]:grid-cols-2");
			// In landscape, more columns.
			expect(c).toContain("min-[600px]:grid-cols-[repeat(auto-fill,minmax(170px,1fr))]");
		}
	});

	it("desktop and tablet keep the usual columns", () => {
		expect(gridClasses("desktop", "m")).toContain("minmax(180px,1fr)");
		expect(gridClasses("tablet", "l")).toContain("minmax(240px,1fr)");
		expect(gridClasses("desktop", "s")).toContain("gap-4");
	});
});

describe("columnsThatFit", () => {
	it("with plenty of room they all fit", () => {
		expect(ids(columnsThatFit(COLS, 2000, desktop))).toEqual(ids(COLS));
	});

	it("removes the lowest-numbered ones first", () => {
		const cols = ids(columnsThatFit(COLS, 1300, desktop));
		expect(cols).not.toContain("custom");
		expect(cols).toContain("price");
	});

	it("when narrow, name, colors, cards and modified remain", () => {
		expect(ids(columnsThatFit(COLS, 200, desktop))).toEqual([
			"name",
			"colors",
			"cards",
			"modified",
		]);
	});

	it("mobile keeps name and cards", () => {
		const mobile = { checkboxes: true, mobile: true, touch: true };
		expect(ids(columnsThatFit(COLS, 391, mobile))).toEqual(["name", "cards"]);
	});

	it("on a very narrow phone, only the name", () => {
		const mobile = { checkboxes: true, mobile: true, touch: true };
		expect(ids(columnsThatFit(COLS, 250, mobile))).toEqual(["name"]);
	});
});

describe("listTemplate", () => {
	it("desktop: checkbox, cover, columns and menu", () => {
		const cols = COLS.slice(0, 2);
		expect(listTemplate(cols, desktop)).toBe("28px 40px minmax(240px,1fr) 96px 32px");
	});

	it("without checkboxes there is no checkbox column", () => {
		expect(listTemplate(COLS.slice(0, 1), { ...desktop, checkboxes: false })).toBe(
			"40px minmax(240px,1fr) 32px",
		);
	});

	it("on mobile the name shrinks all the way and the menu grows for the finger", () => {
		const mobile = { checkboxes: true, mobile: true, touch: true };
		expect(listTemplate([COLS[0], COLS[3]], mobile)).toBe("28px 40px minmax(0,1fr) 64px 56px");
	});
});
