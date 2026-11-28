import { describe, expect, it } from "vitest";
import { columnsThatFit, gridClasses, type ListColumn, listTemplate } from "../layout";

const COLS: ListColumn[] = [
	{ id: "nombre", px: 240 },
	{ id: "colores", px: 96 },
	{ id: "clase", px: 104, quitar: 5 },
	{ id: "cartas", px: 64, movil: true },
	{ id: "coste", px: 96, quitar: 4 },
	{ id: "precio", px: 80, quitar: 6 },
	{ id: "idioma", px: 120, quitar: 2 },
	{ id: "propias", px: 64, quitar: 1 },
	{ id: "modificado", px: 112 },
	{ id: "abierto", px: 112, quitar: 3 },
];

const desktop = { casillas: true, movil: false, tactil: false };
const ids = (c: ListColumn[]) => c.map((x) => x.id);

describe("gridClasses", () => {
	it("mobile gets two columns, and one below 360 px, whatever the size", () => {
		for (const t of ["s", "m", "l"] as const) {
			const c = gridClasses("movil", t);
			expect(c).toContain("grid-cols-1");
			expect(c).toContain("min-[360px]:grid-cols-2");
			// In landscape, more columns.
			expect(c).toContain("min-[600px]:grid-cols-[repeat(auto-fill,minmax(170px,1fr))]");
		}
	});

	it("desktop and tablet keep the usual columns", () => {
		expect(gridClasses("escritorio", "m")).toContain("minmax(180px,1fr)");
		expect(gridClasses("tableta", "l")).toContain("minmax(240px,1fr)");
		expect(gridClasses("escritorio", "s")).toContain("gap-4");
	});
});

describe("columnsThatFit", () => {
	it("with plenty of room they all fit", () => {
		expect(ids(columnsThatFit(COLS, 2000, desktop))).toEqual(ids(COLS));
	});

	it("removes the lowest-numbered ones first", () => {
		const cols = ids(columnsThatFit(COLS, 1300, desktop));
		expect(cols).not.toContain("propias");
		expect(cols).toContain("precio");
	});

	it("when narrow, name, colors, cards and modified remain", () => {
		expect(ids(columnsThatFit(COLS, 200, desktop))).toEqual([
			"nombre",
			"colores",
			"cartas",
			"modificado",
		]);
	});

	it("mobile keeps name and cards", () => {
		const mobile = { casillas: true, movil: true, tactil: true };
		expect(ids(columnsThatFit(COLS, 391, mobile))).toEqual(["nombre", "cartas"]);
	});

	it("on a very narrow phone, only the name", () => {
		const mobile = { casillas: true, movil: true, tactil: true };
		expect(ids(columnsThatFit(COLS, 250, mobile))).toEqual(["nombre"]);
	});
});

describe("listTemplate", () => {
	it("desktop: checkbox, cover, columns and menu", () => {
		const cols = COLS.slice(0, 2);
		expect(listTemplate(cols, desktop)).toBe("28px 40px minmax(240px,1fr) 96px 32px");
	});

	it("without checkboxes there is no checkbox column", () => {
		expect(listTemplate(COLS.slice(0, 1), { ...desktop, casillas: false })).toBe(
			"40px minmax(240px,1fr) 32px",
		);
	});

	it("on mobile the name shrinks all the way and the menu grows for the finger", () => {
		const mobile = { casillas: true, movil: true, tactil: true };
		expect(listTemplate([COLS[0], COLS[3]], mobile)).toBe("28px 40px minmax(0,1fr) 64px 56px");
	});
});
